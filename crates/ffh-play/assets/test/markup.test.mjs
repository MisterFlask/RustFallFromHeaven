// node --test: Civ4 markup (app/markup.js). Rendering is checked with a minimal fake document,
// so that no text ever becomes HTML.
import test from "node:test";
import assert from "node:assert/strict";
import { tokenize, plain, render, ICONS, colorOf, setSpeed, setTurnPercent } from "../app/markup.js";

test("tags become tokens; other brackets stay text", () => {
  assert.deepEqual(tokenize("a[NEWLINE]b"), [{ t: "text", s: "a" }, { t: "br" }, { t: "text", s: "b" }]);
  assert.deepEqual(tokenize("[ICON_BULLET]x"), [{ t: "icon", name: "ICON_BULLET" }, { t: "text", s: "x" }]);
  assert.deepEqual(tokenize("[PARAGRAPH:1][TAB]"), [{ t: "para" }, { t: "tab" }]);
  assert.deepEqual(tokenize("Can Train[SPACE]Warrior"), [{ t: "text", s: "Can Train Warrior" }]);
  assert.deepEqual(tokenize("[LINK=TECH_X]Tech[\\LINK]"), [{ t: "link", target: "TECH_X" }, { t: "text", s: "Tech" }, { t: "/link" }]);
  assert.deepEqual(tokenize("[LINK=X]a[/LINK]"), [{ t: "link", target: "X" }, { t: "text", s: "a" }, { t: "/link" }]);
  assert.deepEqual(tokenize("[COLOR_WARNING_TEXT]w[COLOR_REVERT]"), [{ t: "color", name: "COLOR_WARNING_TEXT" }, { t: "text", s: "w" }, { t: "/color" }]);
  assert.deepEqual(tokenize("[BOLD]b[\\BOLD][H1]h[\\H1]"), [{ t: "bold" }, { t: "text", s: "b" }, { t: "/bold" }, { t: "h1" }, { t: "text", s: "h" }, { t: "/h1" }]);
  // Footnotes, lower case and unknown words with arguments are text.
  assert.deepEqual(tokenize("see [25], [tab] and [SONG=x]"), [{ t: "text", s: "see [25], [tab] and [SONG=x]" }]);
  assert.deepEqual(tokenize(""), []);
  assert.deepEqual(tokenize(null), []);
  assert.deepEqual(tokenize("<b>&amp;</b>"), [{ t: "text", s: "<b>&amp;</b>" }]);
});

test("plain text", () => {
  assert.equal(plain("[ICON_BULLET]One[NEWLINE][ICON_BULLET]Two"), `${ICONS.ICON_BULLET}One\n${ICONS.ICON_BULLET}Two`);
  assert.equal(plain("[COLOR_HIGHLIGHT_TEXT]+2[COLOR_REVERT] [ICON_HAPPY]"), `+2 ${ICONS.ICON_HAPPY}`);
  assert.equal(plain("[ICON_SOMETHING_NEW]"), "[something new]");
  assert.equal(plain("  a [PARAGRAPH:1]b  "), "a\n\nb");
});

test("a number of turns is the game speed's", () => {
  const text = "Runs for [TURNS=30] turns.";
  assert.equal(plain(text), "Runs for 30 turns.");
  setTurnPercent(67);
  assert.equal(plain(text), "Runs for 20 turns.");
  assert.equal(plain("[TURNS=600], [TURNS=50], [TURNS=1]"), "402, 33, 1");
  setTurnPercent(undefined);
  assert.equal(plain(text), "Runs for 30 turns.");
  assert.equal(plain("[TURNS=x]"), "[TURNS=x]");
});

test("other numbers are the game speed's too", () => {
  const text = "[SPEED=hurry:45], [SPEED=anger:10], [SPEED=great_work:4000], [SPEED=discover:2], [SPEED=chance:3]%";
  assert.equal(plain(text), "45, 10, 4000, 2, 3%");
  setSpeed({ hurry: 150, anger: 67, great_work: 67, discover: 67, chance: 67 });
  assert.equal(plain(text), "30, 6, 2680, 1.3, 4.5%");
  setSpeed(undefined);
  assert.equal(plain("[SPEED=hurry]"), "[SPEED=hurry]");
});

test("colours", () => {
  assert.notEqual(colorOf("COLOR_WARNING_TEXT"), colorOf("COLOR_POSITIVE_TEXT"));
  assert.equal(typeof colorOf("COLOR_X"), "string");
});

// A minimal document: elements keep tag, class, data, style and children; text nodes keep text.
function fakeDocument() {
  class Node {
    constructor() {
      this.childNodes = [];
    }
    appendChild(n) {
      this.childNodes.push(n);
      return n;
    }
    get textContent() {
      return this.childNodes.map((c) => c.textContent).join("");
    }
  }
  class Element extends Node {
    constructor(tag) {
      super();
      this.tagName = tag.toUpperCase();
      this.dataset = {};
      this.style = {};
      this.className = "";
      this._text = null;
    }
    set textContent(t) {
      this.childNodes = [new Text(t)];
    }
    get textContent() {
      return super.textContent;
    }
  }
  class Text {
    constructor(t) {
      this.textContent = t;
      this.tagName = "#text";
    }
  }
  return {
    createDocumentFragment: () => new Node(),
    createElement: (t) => new Element(t),
    createTextNode: (t) => new Text(t),
  };
}

test("render builds nodes, never HTML", () => {
  const doc = fakeDocument();
  const f = render("<img src=x onerror=alert(1)>[NEWLINE][COLOR_WARNING_TEXT]careful[COLOR_REVERT] [LINK=UNIT_X]unit[\\LINK]", doc);
  const kinds = f.childNodes.map((n) => n.tagName);
  assert.deepEqual(kinds, ["#text", "BR", "SPAN", "#text", "SPAN"]);
  assert.equal(f.childNodes[0].textContent, "<img src=x onerror=alert(1)>");
  assert.equal(f.childNodes[2].textContent, "careful");
  assert.equal(f.childNodes[2].style.color, colorOf("COLOR_WARNING_TEXT"));
  assert.equal(f.childNodes[4].dataset.target, "UNIT_X");
  assert.equal(f.textContent, "<img src=x onerror=alert(1)>careful unit");
  // An unclosed tag stays open to the end; a stray closing tag is ignored.
  const g = render("[BOLD]a[\\LINK]b", doc);
  assert.equal(g.childNodes.length, 1);
  assert.equal(g.childNodes[0].tagName, "B");
  assert.equal(g.childNodes[0].textContent, "ab");
  // Icons are glyphs with their name as the title.
  const i = render("[ICON_PRODUCTION]", doc);
  assert.equal(i.childNodes[0].textContent, ICONS.ICON_PRODUCTION);
});

// The nodes of a fragment as text: BR, a text, or an item as `level:text`.
const shape = (f) => f.childNodes.map((n) => (/^mk-item/.test(n.className ?? "") ? `${/mk-l(\d)/.exec(n.className)?.[1] ?? 0}:${n.childNodes[1].textContent}` : n.tagName === "BR" ? "BR" : n.textContent));

test("a bulleted line is an item of its own, a list under a bullet one level deeper", () => {
  const doc = fakeDocument();
  // The Raiders trait (view/help/civ.rs): the unit types are the free promotion's.
  const f = render("[COLOR_ALT_HIGHLIGHT_TEXT]Raiders[COLOR_REVERT][NEWLINE][SPACE][SPACE][ICON_BULLET]Free Promotion (Commando)[NEWLINE][SPACE][SPACE][SPACE][SPACE][ICON_BULLET]Recon Units[NEWLINE][SPACE][SPACE][ICON_BULLET]+100% gold", doc);
  assert.deepEqual(shape(f), ["Raiders", "0:Free Promotion (Commando)", "1:Recon Units", "0:+100% gold"]);
  assert.equal(f.childNodes[1].childNodes[0].textContent, ICONS.ICON_BULLET);
  // Three spaces (a leader's promotion on a unit) and a tab are a level too; the deepest is 2.
  assert.deepEqual(shape(render("[SPACE][SPACE][SPACE][ICON_BULLET]a[NEWLINE][TAB][ICON_BULLET]b[NEWLINE][TAB][TAB][TAB][ICON_BULLET]c", doc)), ["1:a", "1:b", "2:c"]);
  // Plain lines keep their breaks, and an empty line between them and a list stays.
  assert.deepEqual(shape(render("a[NEWLINE]b[NEWLINE][NEWLINE][ICON_BULLET]c[NEWLINE]d[NEWLINE][ICON_BULLET]e[NEWLINE][NEWLINE][ICON_BULLET]f", doc)), ["a", "BR", "b", "BR", "BR", "0:c", "d", "0:e", "BR", "0:f"]);
  // A bullet within a line is an icon.
  assert.deepEqual(shape(render("a [ICON_BULLET]b", doc)), ["a ", ICONS.ICON_BULLET, "b"]);
});

test("a tag open across a bulleted line goes on beyond it", () => {
  const doc = fakeDocument();
  const f = render("[COLOR_WARNING_TEXT]x[NEWLINE][ICON_BULLET]y[NEWLINE]z[COLOR_REVERT]w", doc);
  assert.deepEqual(shape(f), ["x", "0:y", "z", "w"]);
  const colour = colorOf("COLOR_WARNING_TEXT");
  assert.equal(f.childNodes[0].style.color, colour);
  assert.equal(f.childNodes[1].childNodes[1].childNodes[0].style.color, colour);
  assert.equal(f.childNodes[2].style.color, colour);
  assert.equal(f.childNodes[3].tagName, "#text");
});
