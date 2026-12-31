// The Armageddon events (docs/ARMAGEDDON_EVENTS.md) and ending (docs/ARMAGEDDON_ENDING.md) on screen:
// - the dialog an event opens when it starts (`openDoomEvent`, one of main.js's deferred popups);
// - the events under way in the top bar, each with its turns left (`renderDoomEvents`);
// - the alerts of what is done at a site and how an event ended (`doomAlerts`);
// - the Armageddon screen, opened by the top bar's counter (`openArmageddonScreen`): the counter and
//   its change a turn, the tally and what averting Armageddon takes, what comes at 75 and 100 (or the
//   timer), the Endless Winter, the lifeboats and the progress toward them, how the player wins; below,
//   the events under way and to come in one column, those that are over in the other.
//
// The words come from the server (`me.doom`, view/cards.rs and view/armageddon.rs); the slots are
// sorted by armageddon_view.js.

import { S, emit, observing } from "./state.js";
import { fill, h, toastNode } from "./dom.js";
import { openModal } from "./modals.js";
import { render as markup } from "./markup.js";
import { keywordChips } from "./keywords.js";
import { calcLines } from "./calc.js";
import { actLines, deckSections, doomNews, hiddenLine, resultRows, stateText, tallyText } from "./armageddon_view.js";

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
  const { running, ahead, hidden, over } = deckSections(d.slots);
  const counter = Math.max(0, Math.min(100, Number(me.armageddon) || 0));
  const summary = h(
    "div.doom-summary",
    h(
      "div.doom-counter",
      h("span.doom-counter-value", `Armageddon counter: ${me.armageddon} of 100`),
      h("span.doom-bar", { role: "img", "aria-label": `${counter} of 100` }, h("span.doom-bar-fill", { style: { width: `${counter}%` } })),
      calcLines(d.calc).map((l) => h("span.doom-calc", l)),
    ),
    h("div.doom-tally", `${tallyText(d.tally)}. ${d.tally?.line ?? ""}`),
    e ? (e.lines ?? []).map((l) => h("div.doom-line", l)) : null,
    e ? winter(e, close) : null,
    e ? lifeboats(e, close) : null,
    e ? races(e, close) : null,
    e?.you ? h("div.doom-you", e.you) : null,
    keywordChips([...(d.reminders ?? []), ...(e?.reminders ?? [])]),
  );
  const unknown = hiddenLine(hidden);
  const coming = h(
    "section.doom-col.doom-ahead",
    { "aria-label": "Seals" },
    running.length ? [h("h3", "Failing seals"), running.map((s) => entry(s, close))] : null,
    ahead.length || unknown ? h("h3", "Seals yet to fail") : null,
    ahead.map((s) => entry(s, close)),
    unknown ? h("div.doom-hidden", unknown) : null,
    !running.length && !ahead.length && !unknown ? h("p.dim", "No seal is left.") : null,
  );
  const past = h("section.doom-col.doom-over", { "aria-label": "Restored or broken" }, h("h3", "Restored or broken"), over.length ? over.map((s) => entry(s, close)) : h("p.dim", "None yet."));
  return [summary, h("div.doom-cols", coming, past)];
}

/** An event's effect, what is done at its site now, and what to do about it and what comes of it. With
 *  `close`, the site's name is a link that closes the screen and shows it on the map. */
function eventBody(s, close = null) {
  return [
    s.help && s.state !== "cleansed" && s.state !== "failed" ? h("div.doom-help", markup(s.help)) : null,
    s.risk ? h(`div.doom-risk${s.risk.startsWith("None") ? ".none" : ""}`, s.risk) : null,
    actLines(s).map((l) => h("div.doom-act", l)),
    h("dl.doom-results", resultRows(s).map(({ cls, label, how, text }) => [
      h(`dt.${cls}`, label),
      h("dd", how ? h("div.doom-how", how[0], close ? h("button.link.doom-place", { title: "Show on the map", onclick: () => showAt(s.x, s.y, close) }, how[1]) : h("b.doom-place", how[1]), how[2]) : null, h("div", markup(text))),
    ])),
  ];
}

/** One event the player knows: its threshold in a column of its own; beside it, its name, where it
 *  stands and its body. */
function entry(s, close) {
  return h(
    `div.doom-entry.${s.state}`,
    { "data-threshold": s.threshold },
    h("span.doom-at", String(s.threshold)),
    h("div.doom-entry-body", h("div.doom-entry-head", h("span.doom-card", s.name), h("span.doom-tag", stateText(s))), eventBody(s, close)),
  );
}

/** The dialog of the event at `threshold`, when it starts. */
export function openDoomEvent(threshold) {
  const d = S.view?.me?.doom;
  const s = d?.slots?.find((x) => x.threshold === threshold);
  if (!s || s.state !== "running") return Promise.resolve(null);
  const m = openModal({
    title: s.name,
    tag: "doom-event",
    className: "doom-event-dialog",
    buttons: [{ label: "Show on map", onClick: () => showAt(s.x, s.y, () => m.close(null)) }, { label: "Continue", primary: true }],
  });
  m.setBody(
    h("div.doom-event-when", h("span", `The seal at ${s.place} is failing`), " · ", h("span.doom-tag", stateText(s))),
    eventBody(s),
    h("div.doom-tally", `${tallyText(d.tally)}. ${d.tally?.line ?? ""}`),
    keywordChips(d.reminders ?? []),
  );
  return m.done;
}

/** The events under way, in the top bar: each with its turns left and who is at its site. */
export function renderDoomEvents() {
  const box = document.getElementById("doom-events");
  if (!box) return;
  const running = observing() ? [] : deckSections(S.view?.me?.doom?.slots).running;
  box.hidden = !running.length;
  box.classList.toggle("has-rows", running.length > 0);
  if (!running.length) return void fill(box);
  fill(box, [
    h("div.ritual-head", h("span.ritual-title", running.length === 1 ? "Seal" : "Seals"), h("button.link.small.ritual-all", { "aria-label": "Every seal", onclick: () => openArmageddonScreen() }, "All")),
    h(
      "div.ritual-rows",
      running.map((s) =>
        h(
          "button.ritual-row.doom-chip",
          {
            "data-threshold": s.threshold,
            "aria-label": `${s.name}, ${s.site}: ${stateText(s)}`,
            tip: () => [h("div.tip-title", s.name), h("div.dim", stateText(s)), eventBody(s)],
            onclick: () => (emit("center", s.x, s.y), emit("flash", s.x, s.y)),
          },
          h("span.ritual-l1", h("span.ritual-name", s.name)),
          h("span.ritual-l2", h("span.ritual-turns", stateText(s)), actLines(s)[0] ? h("span.doom-chip-act", actLines(s)[0].replace(/\.$/, "")) : null),
        ),
      ),
    ),
  ]);
}

/** Shows the events' news among new log `entries` as alerts (`fresh`: as rituals.js ritualAlerts). */
export function doomAlerts(entries, { fresh = false } = {}) {
  if (observing()) return;
  for (const e of doomNews(entries, { fresh, turn: S.view?.turn ?? S.status?.turn })) {
    const at = Array.isArray(e.at) ? e.at : null;
    const el = h(`div.toast.log.doom-alert.${e.verb}`, { role: "status" }, markup(e.text));
    if (at) el.addEventListener("click", () => (emit("center", at[0], at[1]), emit("flash", at[0], at[1])));
    toastNode(el, 12000);
  }
}

/** Closes the screen and shows tile (x, y) on the map. */
function showAt(x, y, close) {
  close();
  emit("center", x, y);
  emit("flash", x, y);
}

/** A button that closes the screen and shows tile (x, y) on the map. */
function showOnMap(x, y, close) {
  return h("button.link.small", { title: "Show on the map", "aria-label": "Show on the map", onclick: () => showAt(x, y, close) }, "⌖");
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
