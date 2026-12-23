// node --test: a leader's tooltip and your traits' line show the traits the leader has now
// (app/infotips.js `leaderTip`, `traitsText`; the `players` query's `leader_now`, `my_leader`).
import test from "node:test";
import assert from "node:assert/strict";
import { setData } from "../app/state.js";
import { leaderTip, traitsText } from "../app/infotips.js";

/** As much of a DOM as `h` and `markup` use: elements and texts with a `textContent`. */
class Node {
  constructor(tag, text = "") {
    this.tagName = tag.toUpperCase();
    this.nodes = [];
    this.text = text;
    this.className = "";
    this.dataset = {};
    this.style = {};
    this.classList = { add: (c) => (this.className = `${this.className} ${c}`.trim()) };
  }
  appendChild(n) {
    this.nodes.push(n);
    return n;
  }
  setAttribute() {}
  addEventListener() {}
  get textContent() {
    return this.text + this.nodes.map((n) => n.textContent).join("");
  }
  set textContent(t) {
    this.nodes = [];
    this.text = t;
  }
}
globalThis.Node = Node;
globalThis.document = {
  createElement: (tag) => new Node(tag),
  createTextNode: (t) => new Node("#text", t),
  createDocumentFragment: () => new Node("#fragment"),
};

setData({ tables: { LeaderHeadType: [{ type: "LEADER_PERPENTACH", name: "Perpentach", effects: "Creative" }] } });
const shown = (tip) => [tip()].flat(Infinity).filter(Boolean).map((n) => n.textContent).join("\n");

test("a leader's tooltip shows its current traits, not those it started with", () => {
  const text = shown(leaderTip(0, { traits: ["Insane", "Raiders"], help: "Insane[NEWLINE]Raiders", reminders: [] }, "Perpentach the Other"));
  assert.match(text, /Perpentach the Other/);
  assert.match(text, /Raiders/);
  assert.doesNotMatch(text, /Creative/);
});

test("without the current traits the tooltip falls back on the static help", () => {
  assert.match(shown(leaderTip(0, null, "Perpentach")), /Creative/);
});

test("your traits in a line", () => {
  assert.equal(traitsText({ traits: ["Insane", "Arcane", "Raiders"] }), "Your traits: Insane, Arcane, Raiders.");
  assert.equal(traitsText({ traits: [] }), null);
  assert.equal(traitsText(null), null);
});
