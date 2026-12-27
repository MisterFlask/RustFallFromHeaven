// The Armageddon screen (docs/CARDS.md, docs/ARMAGEDDON_ENDING.md), opened by a click on the top
// bar's Armageddon counter. At the top, the counter, its change a turn, what comes at 75 and 100
// (or, once Armageddon has begun, the timer), the Endless Winter, the lifeboats, the progress toward the lifeboats
// civilizations make (the most cultured city, the Tower of Mastery, the Altar of the Luonnotar)
// and how the player wins, with the keywords as chips; below, in two columns, the Armageddon
// deck: the cards to come that the player knows (revealed, or seen ahead) and the slots still
// face down, and the cards played. The dialog never grows past the window: its body scrolls
// (modals.js), and the columns fold into one on a narrow window.
//
// The words come from the server (`me.doom`, view/cards.rs and view/armageddon.rs); the slots are
// sorted by armageddon_view.js.

import { S, emit } from "./state.js";
import { h } from "./dom.js";
import { openModal } from "./modals.js";
import { render as markup } from "./markup.js";
import { keywordChips } from "./keywords.js";
import { calcLines } from "./calc.js";
import { deckSections, slotName, STATE_LABEL } from "./armageddon_view.js";

/** Opens the Armageddon screen for the player's view (nothing before the deal, or with the
 *  counter off). */
export function openArmageddonScreen() {
  const me = S.view?.me;
  if (!me?.doom) return null;
  const m = openModal({ title: "Armageddon", tag: "armageddon-screen", wide: true, className: "armageddon-screen" });
  m.setBody(armageddonBody(me, () => m.close(null)));
  return m;
}

/** The screen's body for `me` (the view's `me`); `close` closes the screen (a lifeboat's Show). */
export function armageddonBody(me, close = () => {}) {
  const d = me.doom;
  const e = d.ending ?? null;
  const { played, ahead, hidden } = deckSections(d.slots);
  const counter = Math.max(0, Math.min(100, Number(me.armageddon) || 0));
  const summary = h(
    "div.doom-summary",
    h(
      "div.doom-counter",
      h("span.doom-counter-value", `Armageddon counter: ${me.armageddon} of 100`),
      h("span.doom-bar", { role: "img", "aria-label": `${counter} of 100` }, h("span.doom-bar-fill", { style: { width: `${counter}%` } })),
      calcLines(d.calc).map((l) => h("span.doom-calc", l)),
    ),
    e ? (e.lines ?? []).map((l) => h("div.doom-line", l)) : null,
    e ? winter(e, close) : null,
    e ? lifeboats(e, close) : null,
    e ? races(e, close) : null,
    e?.you ? h("div.doom-you", e.you) : null,
    keywordChips([...(d.reminders ?? []), ...(e?.reminders ?? [])]),
  );
  const coming = h(
    "section.doom-col.doom-ahead",
    { "aria-label": "Coming up" },
    h("h3", "Coming up"),
    ahead.map(entry),
    hidden.length
      ? h(
          "div.doom-hidden",
          "Face down: ",
          hidden.map((t, i) => [i ? ", " : null, h("span", { "data-threshold": t }, String(t))]),
          ".",
        )
      : null,
    !ahead.length && !hidden.length ? h("p.dim", "Every card has been played.") : null,
  );
  const past = h("section.doom-col.doom-played", { "aria-label": "Played" }, h("h3", "Played"), played.length ? played.map(entry) : h("p.dim", "No card played yet."));
  return [summary, h("div.doom-cols", coming, past)];
}

/** One slot the player knows: its threshold in a column of its own; beside it, its card (with its
 *  stage) and, for a slot to come, whether it is revealed or seen ahead; below them, the card's
 *  effect. */
function entry(s) {
  return h(
    `div.doom-entry.${s.state}`,
    { "data-threshold": s.threshold },
    h("span.doom-at", String(s.threshold)),
    h(
      "div.doom-entry-body",
      h(
        "div.doom-entry-head",
        h("span.doom-card", slotName(s)),
        s.state !== "fired" ? h("span.doom-tag", STATE_LABEL[s.state] ?? s.state) : null,
      ),
      s.card && s.help ? h("div.doom-help", markup(s.help)) : null,
    ),
  );
}

/** A button that closes the screen and shows tile (x, y) on the map. */
function showOnMap(x, y, close) {
  return h("button.link.small", { title: "Show on the map", "aria-label": "Show on the map", onclick: () => (close(), emit("center", x, y), emit("flash", x, y)) }, "⌖");
}

/** The progress toward the lifeboats civilizations make (`ending.races`, view/armageddon.rs): for
 *  the most cultured city, the Tower of Mastery and the Altar of the Luonnotar, a line per
 *  civilization in the race (the player's own marked) or the line that says nobody is. */
function races(e, close) {
  const list = e.races ?? [];
  if (!list.length) return null;
  return h(
    "div.doom-races",
    h("div.doom-races-head", "Lifeboat progress"),
    list.map((r) =>
      h(
        "div.doom-race",
        { "data-race": r.key },
        h("div.doom-race-label", r.label, r.note && r.rows.length ? h("span.dim", ` · ${r.note}`) : null),
        r.rows.length
          ? r.rows.map((row) =>
              h(
                `div.doom-race-row${row.mine ? ".mine" : ""}`,
                h("span.doom-race-who", row.who),
                h("span", ` · ${row.text}`),
                row.x != null && row.y != null ? showOnMap(row.x, row.y, close) : null,
              ),
            )
          : h("div.doom-race-row.dim", r.none),
      ),
    ),
  );
}

/** The Endless Winter, once Auric has ascended (`ending.winter`): the city and who holds it, with a
 *  button that shows it on the map, and where the winter stands; or that it is over, and why. */
function winter(e, close) {
  const w = e.winter;
  if (!w) return null;
  return h(
    `div.doom-winter${w.over ? ".over" : ""}`,
    h("div.doom-winter-head", "❄ Endless Winter", w.over ? h("span.dim", " · over") : null),
    w.over ? null : h("div.doom-winter-city", `${w.city} · ${w.owner}`, showOnMap(w.x, w.y, close)),
    h("div", w.text),
  );
}

/** The lifeboats (lifeboat sites before 100), one line each with its city and holder, and a
 *  button that closes the screen and shows the city on the map. */
function lifeboats(e, close) {
  const boats = e.lifeboats ?? [];
  if (!boats.length) return null;
  return h(
    "div.doom-boats",
    h("div.doom-boats-head", e.began ? "Lifeboats" : "Lifeboat sites"),
    boats.map((b) =>
      h(
        `div.doom-boat${b.razed ? ".razed" : ""}`,
        h("span.doom-boat-kind", b.kind),
        b.razed ? h("span.warn", " · razed") : h("span", ` · ${b.city ?? "no city"}${b.holder ? ` · ${b.holder}` : ""}`),
        b.note ? h("span.dim", ` · ${b.note}`) : null,
        b.razed ? null : showOnMap(b.x, b.y, close),
      ),
    ),
  );
}
