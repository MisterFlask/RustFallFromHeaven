// node --test: keywords and reminder text (docs/PLAY_DESIGN.md, "Keywords and reminder text"):
// the chips of an entry, the reminders a chip shows, where the reminder boxes go beside or below
// a tooltip (app/keyword_view.js), and the keyword marks of the markup (app/markup.js).
import test from "node:test";
import assert from "node:assert/strict";
import * as K from "../app/keyword_view.js";
import { readFileSync } from "node:fs";
import { tokenize, plain, setTurnPercent } from "../app/markup.js";

const WR = { key: "KEYWORD_WORLD_RITUAL", name: "World Ritual", text: "One in progress per player.", with: ["KEYWORD_WORLD_RITUAL", "KEYWORD_RITUAL"] };
const R = { key: "KEYWORD_RITUAL", name: "Ritual", text: "Cannot be hurried with gold.", with: ["KEYWORD_RITUAL"] };
const C = { key: "KEYWORD_X", name: "X", text: "A rule.", with: ["KEYWORD_X"] };

test("an entry's chips are its reminders, in the server's order", () => {
  assert.deepEqual(K.chipsOf([WR, R, C]).map((c) => c.name), ["World Ritual", "Ritual", "X"]);
  assert.deepEqual(K.chipsOf(undefined), []);
});

test("a chip shows its own reminder and those it implies", () => {
  assert.deepEqual(K.remindersFor([WR, R, C], "KEYWORD_WORLD_RITUAL").map((r) => r.name), ["World Ritual", "Ritual"]);
  assert.deepEqual(K.remindersFor([WR, R, C], "KEYWORD_X").map((r) => r.name), ["X"]);
  assert.deepEqual(K.remindersFor([R], "KEYWORD_X"), []);
  // Without `with`: the reminder alone.
  assert.deepEqual(K.remindersFor([{ key: "A", name: "A", text: "a" }], "A").map((r) => r.key), ["A"]);
});

test("the reminder boxes go beside the tooltip on a wide window, below it on a narrow one", () => {
  const wide = K.tipLayout({ x: 100, y: 100, vw: 1280, vh: 800, main: { w: 300, h: 200 }, side: { w: 240, h: 150 } });
  assert.equal(wide.stacked, false);
  assert.deepEqual(wide.main, { left: 114, top: 114 });
  assert.deepEqual(wide.side, { left: 114 + 300 + 6, top: 114 });
  const narrow = K.tipLayout({ x: 20, y: 100, vw: 420, vh: 844, main: { w: 380, h: 200 }, side: { w: 380, h: 150 } });
  assert.equal(narrow.stacked, true);
  assert.deepEqual(narrow.side, { left: narrow.main.left, top: narrow.main.top + 200 + 6 });
  assert.ok(narrow.main.left >= 4 && narrow.main.left + 380 <= 420);
  // At the window's right edge the whole goes left of the pointer.
  const edge = K.tipLayout({ x: 1200, y: 100, vw: 1280, vh: 800, main: { w: 300, h: 200 }, side: { w: 240, h: 150 } });
  assert.equal(edge.main.left, 1200 - 14 - 546);
  assert.equal(edge.side.left, edge.main.left + 306);
  // Near the bottom it goes up.
  const low = K.tipLayout({ x: 10, y: 780, vw: 1280, vh: 800, main: { w: 300, h: 200 }, side: { w: 240, h: 260 } });
  assert.equal(low.main.top, 780 - 14 - 260);
  // No reminders: the tooltip alone; reminders alone (a chip): the boxes at the pointer.
  assert.equal(K.tipLayout({ x: 0, y: 0, vw: 800, vh: 600, main: { w: 100, h: 50 } }).side, null);
  assert.deepEqual(K.tipLayout({ x: 50, y: 50, vw: 800, vh: 600, main: { w: 0, h: 0 }, side: { w: 240, h: 90 } }).side, { left: 64, top: 64 });
});

test("a tooltip anchored to its element goes below, above, right or left of it, never over it", () => {
  const main = { w: 300, h: 200 };
  const side = { w: 240, h: 150 };
  const covers = (at, r, w, h) => at.main.left < r.right && at.main.left + w > r.left && at.main.top < r.bottom && at.main.top + h > r.top;
  // Room below: under it, at its left.
  const r = { left: 100, top: 100, right: 260, bottom: 130 };
  const below = K.anchoredLayout({ rect: r, vw: 1280, vh: 800, main, side });
  assert.equal(below.fits, true);
  assert.deepEqual(below.main, { left: 100, top: 136 });
  assert.deepEqual(below.side, { left: 100 + 300 + 6, top: 136 });
  // Near the window's right edge the block moves left to stay inside.
  const edge = K.anchoredLayout({ rect: { left: 1100, top: 100, right: 1200, bottom: 130 }, vw: 1280, vh: 800, main, side });
  assert.equal(edge.main.left, 1280 - 4 - 546);
  // No room below: above it.
  const low = { left: 100, top: 700, right: 260, bottom: 730 };
  const above = K.anchoredLayout({ rect: low, vw: 1280, vh: 800, main, side });
  assert.equal(above.fits, true);
  assert.equal(above.main.top, 700 - 6 - 200);
  // A tall element (a list's row on a phone on its side): to its right, else to its left.
  const tall = { left: 10, top: 20, right: 200, bottom: 370 };
  const right = K.anchoredLayout({ rect: tall, vw: 844, vh: 390, main, side });
  assert.equal(right.fits, true);
  assert.deepEqual(right.main, { left: 206, top: 20 });
  assert.ok(!covers(right, tall, 546, 200));
  const farRight = { left: 600, top: 20, right: 840, bottom: 370 };
  const left = K.anchoredLayout({ rect: farRight, vw: 844, vh: 390, main, side });
  assert.equal(left.fits, true);
  assert.equal(left.main.left, 600 - 6 - 546);
  // Nowhere: not fitting, at tipLayout's place by the element's corner.
  const big = { w: 640, h: 380 };
  const none = K.anchoredLayout({ rect: { left: 300, top: 150, right: 500, bottom: 200 }, vw: 844, vh: 390, main: big });
  assert.equal(none.fits, false);
  const t = K.tipLayout({ x: 300, y: 200, vw: 844, vh: 390, main: big });
  assert.deepEqual(none.main, t.main);
  // A narrow window: the reminders under the tooltip, the block below the element.
  const narrow = K.anchoredLayout({ rect: { left: 20, top: 50, right: 120, bottom: 80 }, vw: 420, vh: 844, main: { w: 380, h: 200 }, side: { w: 380, h: 150 } });
  assert.equal(narrow.stacked, true);
  assert.deepEqual(narrow.main, { left: 20, top: 86 });
  assert.deepEqual(narrow.side, { left: 20, top: 86 + 200 + 6 });
});

test("a keyword mark is a token of its own; its plain text is the word", () => {
  const t = tokenize("Every project is a [KW=KEYWORD_RITUAL]ritual[\\KW] here.");
  assert.deepEqual(t, [
    { t: "text", s: "Every project is a " },
    { t: "kw", key: "KEYWORD_RITUAL" },
    { t: "text", s: "ritual" },
    { t: "/kw" },
    { t: "text", s: " here." },
  ]);
  assert.equal(plain("Every project is a [KW=KEYWORD_RITUAL]ritual[\\KW] here."), "Every project is a ritual here.");
});

test("a reminder's turns are drawn as this game's, never as markup", () => {
  const keywords = readFileSync(new URL("../app/keywords.js", import.meta.url), "utf8");
  assert.match(keywords, /\.map\(\(s\) => plain\(s\)\.trim\(\)\)/);
  setTurnPercent(67);
  assert.equal(plain("another every [TURNS=10] turns"), "another every 6 turns");
  setTurnPercent(100);
});
