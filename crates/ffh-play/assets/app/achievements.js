// Achievements (docs/HUMAN.md, "Achievements"): the popup when one is earned and the screen that
// lists them (the menu's and the title screen's Achievements). The server says how far the game has
// come (the view's `achievements`, src/view/achievements.rs); achievement_profile.js keeps what
// this browser earned.

import { h } from "./dom.js";
import { S, observing } from "./state.js";
import { openModal } from "./modals.js";
import { render as markup } from "./markup.js";
import { byGroup, loadProfile, saveProfile, standing, takeProgress, tally } from "./achievement_profile.js";

/** How long a popup stays, and the most shown one by one: more at once are one popup. */
const SHOW_MS = 7000;
const ONE_BY_ONE = 3;

const TROPHY =
  '<svg viewBox="0 0 24 24" aria-hidden="true"><path fill="currentColor" d="M6 2h12v2h4v4c0 3-2 5-5 5.3-.8 1.7-2.2 2.9-4 3.3V19h4v3H7v-3h4v-2.4c-1.8-.4-3.2-1.6-4-3.3C4 13 2 11 2 8V4h4zm0 4H4v2c0 1.5.8 2.7 2.2 3.1C6 10 6 8 6 6zm12 0c0 2 0 4-.2 5.1C19.2 10.7 20 9.5 20 8V6z"/></svg>';

function trophy() {
  const el = h("span.ach-trophy");
  el.innerHTML = TROPHY;
  return el;
}

const list = () => S.data?.achievements ?? [];

/** `12 of 46` (the title screen's Achievements), or null before the list is known. */
export function achievementsCount() {
  return list().length ? `${tally(loadProfile(), list())} of ${list().length}` : null;
}

/** A new view (main.js): what it earned is kept and announced. */
export function achievementsChanged() {
  const { profile, earned, changed } = takeProgress(loadProfile(), list(), S.view?.achievements, Date.now());
  if (!changed) return;
  saveProfile(profile);
  if (!earned.length) return;
  if (earned.length > ONE_BY_ONE) queue.push(earned);
  else queue.push(...earned.map((a) => [a]));
  if (!showing) next();
}

// ---------------------------------------------------------------------------------------------
// The popup

/** What waits to be announced: the achievements of each popup. */
const queue = [];
let showing = false;

function next() {
  if (!queue.length) return void (showing = false);
  showing = true;
  // The battle screens tell their result first, and the title screen covers the game.
  if (document.body.classList.contains("battle-open") || document.body.classList.contains("title-up")) return void setTimeout(next, 500);
  const some = queue.shift();
  const [a] = some;
  const one = some.length === 1;
  const el = h(
    "button.ach-popup",
    { type: "button", onclick: () => (openAchievements(one ? a.id : null), leave()) },
    trophy(),
    h(
      "span.ach-popup-text",
      h("span.ach-popup-head", one ? "Achievement unlocked" : "Achievements unlocked"),
      h("span.ach-name", one ? a.name : `${some.length} achievements`),
      h("span.ach-text", one ? markup(a.text) : some.map((x) => x.name).join(", ")),
      one && a.flavor ? h("span.ach-flavor", a.flavor) : null,
    ),
  );
  let left = false;
  const leave = () => {
    if (left) return;
    left = true;
    el.classList.add("leaving");
    setTimeout(() => (el.remove(), next()), 300);
  };
  box().replaceChildren(el);
  setTimeout(leave, SHOW_MS);
}

/** Where popups show, over dialogs too: a live region there before its text comes. */
function box() {
  let el = document.getElementById("ach-popups");
  if (!el) document.body.append((el = h("div#ach-popups", { role: "status" })));
  return el;
}

// ---------------------------------------------------------------------------------------------
// The screen

function card(profile, a, i) {
  const s = standing(profile, list(), S.view?.achievements, i);
  return h(
    `div.ach-card${s.done ? ".done" : ""}`,
    { "data-achievement": a.id },
    trophy(),
    h(
      "div.ach-card-text",
      h("div.ach-name", a.name, s.done ? null : h("span.ui-sr", " (locked)")),
      h("div.ach-text", markup(a.text)),
      a.flavor ? h("div.ach-flavor", a.flavor) : null,
      s.done
        ? h("div.ach-date", `Unlocked ${new Date(s.at).toLocaleDateString(undefined, { year: "numeric", month: "short", day: "numeric" })}`)
        : s.goal > 1
          ? h("div.ach-progress", meter(s.have, s.goal), h("span.ach-count", `${s.have.toLocaleString()} / ${s.goal.toLocaleString()}`))
          : null,
    ),
  );
}

function meter(have, goal) {
  return h("span.ach-meter", { "aria-hidden": "true" }, h("span", { style: { width: `${(100 * have) / goal}%` } }));
}

/** Every achievement, by group; `focus`: the id to bring into view. */
export function openAchievements(focus = null) {
  const profile = loadProfile();
  const all = list();
  const n = tally(profile, all);
  // A game that earns none says so (one only watched has no player to earn them).
  const off = S.view && !S.view.achievements && !observing();
  const m = openModal({
    title: "Achievements",
    tag: "achievements",
    wide: true,
    className: "achievements",
    body: [
      h("div.ach-total", h("b", `${n} of ${all.length} unlocked`), meter(n, all.length || 1)),
      off ? h("p.ach-off.warn", "Achievements are off in this game: a debug tool was used.") : null,
      byGroup(all).map(({ group, items }) => [
        h("h4", `${group} `, h("span.dim", `${items.filter(([a]) => Object.hasOwn(profile.earned, a.id)).length}/${items.length}`)),
        h("div.ach-grid", items.map(([a, i]) => card(profile, a, i))),
      ]),
    ].flat(2),
    buttons: [{ label: "Close", value: null }],
  });
  if (focus) m.el.querySelector(`[data-achievement="${focus}"]`)?.scrollIntoView({ block: "center" });
  return m;
}
