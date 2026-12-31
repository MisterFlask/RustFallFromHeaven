// Screens and deferred popups (design §5.1 "Setup and files", "Popups and decisions",
// "Empire"): new game, load, save, game over, crash and stuck screens,
// the event and vote popups, the keys, and a raw request box for testers.

import * as api from "./api.js";
import { S, emit, dname, tname, tidx, turns, voteChoiceLabel, teamName, me, saveNameOfPath, scoreText, observing, isCivilization } from "./state.js";
import { h, fill, toast, coarse, errorText } from "./dom.js";
import { tip } from "./tips.js";
import { openModal, ask } from "./modals.js";
import { addHelp, openHelp } from "./help.js";
import { run } from "./commands.js";
import { render as markup, plain } from "./markup.js";
import { choiceHelp, infoTip } from "./infotips.js";
import { illuminate, bannerEl } from "./look.js";
import { perkView } from "./perks.js";
import { leaderPortrait, teamPortrait, PORTRAIT } from "./portraits.js";
import { hd2dSkin, pennantFlag } from "./isoui.js";
import { civShortName } from "./iso.js";
import { playerColor } from "./tiles.js";

// ---------------------------------------------------------------------------------------------
// Events, votes and elections (deferred popups, design §2.3).

/** An event popup (`pending.events[]`). Resolves "chosen", "later" or null. */
export async function openEvent(ev) {
  let result = null;
  const err = h("p.error");
  const options = h(
    "div.options",
    ev.options.map((o) => {
      // The help of the trait the option gives (`info`), under it as well as in its tooltip: a
      // phone has no hover.
      const help = choiceHelp(o.info, dname("EventType", o.event));
      return h(
        "button.option",
        {
          disabled: !o.enabled,
          tip: o.info ? infoTip(o.info[0], o.info[1]) : null,
          // Why it cannot be chosen: the check of the rules' gate that fails (`why`).
          title: o.enabled || o.info ? null : (o.why ?? null),
          "data-event": o.event,
          onclick: async () => {
            const reply = await run({ c: "event", triggered: ev.triggered, event: o.event });
            if (reply) {
              result = "chosen";
              m.close("chosen");
            }
          },
        },
        h("span", markup(dname("EventType", o.event))),
        o.effects?.length ? h("small", o.effects.map((e) => plain(e)).join(" · ")) : null,
        help ? h("small.option-help", markup(help)) : null,
        !o.enabled && o.why ? h("span.dim.small.event-why", o.why) : null,
      );
    }),
  );
  const where = ev.plot ? h("button.link", { onclick: () => emit("center", ev.plot[0], ev.plot[1]) }, "Show on the map") : null;
  const m = openModal({
    title: dname("EventTriggerType", ev.trigger),
    body: [h("p.page-text", illuminate(markup(ev.text))), where, options, err],
    buttons: [{ label: "Later", value: "later", title: "Answer later (ending the turn without an answer drops the event)" }],
    tag: "event",
    className: "event",
    wide: ev.options.some((o) => o.info),
  });
  const v = await m.done;
  return result ?? v;
}

/** A vote popup (`pending.votes[]`): a candidate (a team) by its leader's portrait. Resolves
 *  "chosen", "later" or null. */
export async function openVote(v) {
  let result = null;
  const choices = h(
    "div.options",
    v.choices.map((c) =>
      h(
        "button.option",
        {
          "data-choice": c,
          onclick: async () => {
            const reply = await run({ c: "vote", vote: v.vote, choice: c });
            if (reply) {
              result = "chosen";
              m.close("chosen");
            }
          },
        },
        c >= 0 ? h("span.vote-choice", teamPortrait(c, { size: PORTRAIT.small }), h("span", voteChoiceLabel(c))) : voteChoiceLabel(c),
      ),
    ),
  );
  const m = openModal({
    title: dname("VoteSourceType", v.source),
    body: [h("p.page-text", illuminate(markup(v.text))), choices],
    buttons: [{ label: "Later", value: "later", title: "Unanswered votes get one more turn, then abstain" }],
    tag: "vote",
    className: "event",
  });
  const r = await m.done;
  return result ?? r;
}

/** The secretary general's election (`pending.elections[]`, C++ BUTTONPOPUP_CHOOSEELECTION):
 *  one button per resolution, then "None". Resolves "chosen", "later" or null. */
export async function openElection(e) {
  let result = null;
  const err = h("p.error");
  const send = async (option) => {
    const reply = await run({ c: "election", selection: e.selection, option });
    if (reply) {
      result = "chosen";
      m.close("chosen");
    }
  };
  const options = h(
    "div.options",
    e.options.map((o, i) => h("button.option", { "data-option": i, onclick: () => send(i) }, h("span", markup(o.text || dname("VoteType", o.vote))))),
    h("button.option", { "data-option": "none", onclick: () => send(null) }, h("span", "None")),
  );
  const m = openModal({
    title: dname("VoteSourceType", e.source),
    body: [h("p", "As Head Councilor, choose the resolution to put to the vote."), options, err],
    buttons: [{ label: "Later", value: "later", title: "Answer later (ending the turn without an answer doesn't put a resolution to the vote)" }],
    tag: "election",
  });
  const r = await m.done;
  return result ?? r;
}

// ---------------------------------------------------------------------------------------------
// New game, load, save.

function select(name, list, value, { none = null } = {}) {
  return h(
    "select",
    { name, id: `ng-${name}` },
    none ? h("option", { value: "" }, none) : null,
    list.map((e) => h("option", { value: e.type, selected: e.id === value }, e.name)),
  );
}

/** The tag of the New game dialog opened from the title screen with no game; main.js closes it
 *  once a game exists (also one another client started). One opened over a game is "newgame". */
export const NEWGAME_REQUIRED = "newgame-required";

/** Type-name prefixes mapped to static data tables (`S.data.tables`), for `[LINK=TYPE]` tooltips. */
const LINK_KINDS = [
  ["UNIT_", "UnitType"],
  ["BUILDING_", "BuildingType"],
  ["SPELL_", "SpellType"],
  ["PROMOTION_", "PromotionType"],
  ["CIVIC_", "CivicType"],
  ["PROJECT_", "ProjectType"],
  ["IMPROVEMENT_", "ImprovementType"],
  ["TECH_", "TechType"],
  ["BONUS_", "BonusType"],
  ["RELIGION_", "ReligionType"],
  ["TRAIT_", "TraitType"],
];

/** Resolves a Civ4 `[LINK=target]` type name to `[kind, index]`, or null. */
function resolveLink(target) {
  if (!target || target === "literal") return null;
  for (const [prefix, kind] of LINK_KINDS) {
    if (target.startsWith(prefix)) {
      const i = tidx(kind, target);
      if (i >= 0) return [kind, i];
    }
  }
  return null;
}

/** Finds an entry index in `S.data.tables[kind]` by display name, preferring non-hidden entries. */
function findByName(kind, name) {
  const list = S.data?.tables?.[kind];
  if (!list || !name) return -1;
  let fallback = -1;
  for (let i = 0; i < list.length; i++) {
    if (list[i].name !== name) continue;
    if (!list[i].hidden) return i;
    if (fallback < 0) fallback = i;
  }
  return fallback;
}

/** Attaches rich `infoTip` hover/tap tooltips to every `[LINK=TYPE]` inside `root`. */
function wireLinkTips(root) {
  if (!root) return;
  for (const el of root.querySelectorAll("span.link[data-target]")) {
    const hit = resolveLink(el.dataset.target);
    if (!hit) continue;
    el.classList.add("has-tip");
    el.tabIndex = 0;
    tip(el, infoTip(hit[0], hit[1]));
  }
}

/** Wraps a display name as an interactive tooltip span if found in `kinds`, else plain text. */
function namedTipNode(name, kinds) {
  for (const kind of kinds) {
    const i = findByName(kind, name);
    if (i >= 0) {
      const el = h("span.link.has-tip", { tabIndex: 0 }, name);
      tip(el, infoTip(kind, i));
      return el;
    }
  }
  return document.createTextNode(name);
}

/** Section labels whose top-level bullet items name entities from these `S.data` tables. */
const SECTION_ENTITY_KINDS = {
  Hero: ["UnitType"],
  "Unique Units": ["UnitType"],
  "Blocked Units": ["UnitType"],
  "Unique Buildings": ["BuildingType"],
  "Blocked Buildings": ["BuildingType"],
  "Starting Technologies": ["TechType"],
  "Civilization Trait": ["TraitType"],
  "World Spell": ["SpellType", "ProjectType"],
};

/** Attaches entity tooltips to top-level list items (`Ours`, `Ours - (Default)`, `Name (...)`)
 *  in a civilization fact card whose section names data entries. */
function wireSectionEntityTips(card, heading) {
  const kinds = SECTION_ENTITY_KINDS[heading];
  if (!kinds) return;
  for (const item of card.querySelectorAll(".mk-item:not(.mk-l1):not(.mk-l2)")) {
    const body = item.querySelector(".mk-body");
    if (!body || body.querySelector("span.link")) continue;
    const text = body.textContent ?? "";
    const rep = /^(.+?) - \((.+)\)$/.exec(text);
    if (rep) {
      body.replaceChildren(namedTipNode(rep[1], kinds), " - (", namedTipNode(rep[2], kinds), ")");
      continue;
    }
    const paren = /^(.+?)( \(.+\))$/.exec(text);
    if (paren) {
      const node = namedTipNode(paren[1], kinds);
      if (node.nodeType === 1) body.replaceChildren(node, paren[2]);
      continue;
    }
    const node = namedTipNode(text, kinds);
    if (node.nodeType === 1) body.replaceChildren(node);
  }
}

/** Splits `civ_help` or `leader_help` (view/help/civ.rs) into its intro lines and named sections. */
function parseHelpSections(help, name) {
  if (!help) return { intro: [], sections: [] };
  const [introRaw, ...rest] = help.split(/\[NEWLINE\](?=\[COLOR_ALT_HIGHLIGHT_TEXT\])/);
  const intro = introRaw.split("[NEWLINE]");
  if (plain(intro[0]) === name) intro.shift();
  const sections = rest.map((s) => {
    const [label, ...items] = s.split("[NEWLINE]");
    return { heading: plain(label), label, body: items.join("[NEWLINE]") };
  });
  return { intro: intro.filter((l) => l.length > 0), sections };
}

/** Builds a `.ng-fact` card from a parsed section and wires entity tooltips inside it. */
function factCard(sec, extraClass = "") {
  const card = h(`div.ng-fact${extraClass}`, h("strong", markup(sec.label)), markup(sec.body));
  wireLinkTips(card);
  wireSectionEntityTips(card, sec.heading);
  return card;
}

/** `leader_help` (view/help/civ.rs) rendered as intro lines plus one `.ng-fact` per trait. */
function setupFacts(help, name) {
  const { intro, sections } = parseHelpSections(help, name);
  if (!intro.length && !sections.length) return null;
  const profile = intro.length ? h("div.ng-profile", markup(intro.join("[NEWLINE]"))) : null;
  if (profile) wireLinkTips(profile);
  return [profile, sections.map((sec) => factCard(sec))];
}

/** Sections placed in the left profile column under the leader, in display order. */
const CIV_PROFILE_ORDER = ["Civilization Trait", "Default Race", "Palace", "Starting Technologies", "Terrain Modifier"];

/** Sections placed in the main right-hand grid, with Special Abilities and World Spell first. */
const CIV_MAIN_ORDER = ["Special Abilities", "World Spell", "Hero", "Unique Units", "Unique Buildings", "Blocked Units", "Blocked Buildings"];

/** Splits a civilization's `civ_help` into left-column profile cards and right-column gameplay
 *  cards so distinctive mechanics (`Special Abilities`, `World Spell`) appear first. */
function setupCivPanels(help, name) {
  const { intro, sections } = parseHelpSections(help, name);
  const byHeading = new Map(sections.map((s) => [s.heading, s]));
  const used = new Set();
  const take = (headings) =>
    headings.flatMap((hName) => {
      const s = byHeading.get(hName);
      if (!s) return [];
      used.add(hName);
      return [s];
    });
  const profileSecs = take(CIV_PROFILE_ORDER);
  const mainSecs = [...take(CIV_MAIN_ORDER), ...sections.filter((s) => !used.has(s.heading))];
  const profile = profileSecs.map((s) => factCard(s));
  const introEl = intro.length ? h("div.ng-profile", markup(intro.join("[NEWLINE]"))) : null;
  if (introEl) wireLinkTips(introEl);
  const main = [
    introEl,
    ...mainSecs.map((s) => {
      const cls = s.heading === "Special Abilities" ? ".ng-fact-wide.ng-special" : s.heading === "World Spell" ? ".ng-fact-wide" : "";
      return factCard(s, cls);
    }),
  ].filter(Boolean);
  return { profile, main };
}

/** The new-game screen (design §5.1): the civilization (a list with its banners; the chosen one's
 *  distinctive abilities, traits, race, palace, world spell, and unique units/buildings) and its
 *  leader (cards with their portraits; the chosen one's portrait and traits), or random; then
 *  the world: opponents, size, speed, difficulty, climate, sea level, seed and the game's name;
 *  the game options and victories. And the debug start at war (`session war_start`: these
 *  settings, an AI-only game played until a battle, the attacked civilization yours just before
 *  it). */
export function newGame({ dismissible = true, noGame = false } = {}) {
  const st = S.setup;
  if (!st) return null;
  const d = st.defaults;
  // The chosen civilization and leader (type names; "" is random) live in the two <select>s, kept
  // as the form's values (hidden: the list and the cards drive them).
  const civ = select("civ", st.civilizations, d.civ, { none: "Random" });
  civ.hidden = true;
  const leader = h("select", { name: "leader", id: "ng-leader", hidden: true });
  const civList = h("div.civ-list", { role: "listbox", "aria-label": "Civilization" });
  const civInfo = h("div.civ-info");
  const civRow = (type, name) =>
    h(
      "button.civ-item",
      { role: "option", "data-civ": type, title: name, onclick: () => pickCiv(type) },
      bannerEl(type || "CIVILIZATION_RANDOM", { u: 2 }) ?? h("span.civ-swatch"),
      h("span.civ-name", name),
    );
  const civs = [...st.civilizations].sort((x, y) => x.name.localeCompare(y.name));
  civList.append(civRow("", "Random"), ...civs.map((c) => civRow(c.type, c.name)));
  const leaderOf = (type) => (type ? st.leaders.find((x) => x.type === type) : null);
  const leaderCard = (l) =>
    h(
      "button.leader-card",
      { "data-leader": l ? l.type : "", title: l ? l.name : "A random leader", onclick: () => pickLeader(l ? l.type : "") },
      leaderPortrait(l ? l.type : "LEADER_RANDOM", { size: PORTRAIT.small, title: l ? l.name : "A random leader" }),
      h("span.leader-name", l ? l.name : "Random"),
    );
  // The chosen leader's portrait (a hooded stranger while it is random), name and traits.
  const face = h("div.ng-portrait");
  const who = h("div.ng-who");
  const about = h("div.ng-about");
  const showLeader = () => {
    const c = st.civilizations.find((x) => x.type === civ.value);
    const l = leaderOf(leader.value);
    face.replaceChildren(leaderPortrait(leader.value || "LEADER_RANDOM", { size: PORTRAIT.large, title: l?.name ?? "A random leader" }) ?? "");
    const help = l && (c?.leader_help?.[l.type] ?? l.help);
    fill(
      who,
      c ? h("div.ng-leader-name", l ? l.name : "A random leader") : null,
      help
        ? h("div.ng-leader", setupFacts(help, l.name))
        : h("div.dim", c ? "Any of this civilization's leaders." : "Your civilization and leader are revealed on the first turn."),
    );
    for (const b of civInfo.querySelectorAll("button.leader-card")) {
      const chosen = b.dataset.leader === leader.value;
      b.classList.toggle("chosen", chosen);
      b.setAttribute("aria-pressed", String(chosen));
    }
    about.scrollTop = 0;
  };
  const pickLeader = (type) => {
    leader.value = type;
    showLeader();
  };
  const pickCiv = (type) => {
    civ.value = type;
    for (const b of civList.querySelectorAll("button.civ-item")) {
      const on = b.dataset.civ === type;
      b.classList.toggle("chosen", on);
      b.setAttribute("aria-selected", String(on));
    }
    const c = st.civilizations.find((x) => x.type === type);
    leader.replaceChildren(h("option", { value: "" }, "Random"), ...(c ? c.leaders.map((l) => h("option", { value: st.leaders[l].type }, st.leaders[l].name)) : []));
    const panels = c?.help ? setupCivPanels(c.help, c.name) : { profile: [], main: [] };
    civInfo.dataset.realm = type || "random";
    // One scroll for the leader and the civilization. Keep extended history below the rules.
    fill(
      about,
      c ? h("div.ng-bio", who, panels.profile.length ? h("div.ng-civ-profile", panels.profile) : null) : null,
      panels.main.length ? h("div.ng-facts", panels.main) : null,
      c?.pedia ? h("details.ng-pedia", h("summary", "From the Civilopedia"), h("div", markup(c.pedia))) : null,
    );
    fill(
      civInfo,
      h(
        "div.civ-head",
        face,
        h(
          "div.civ-head-text",
          h("div.civ-title", bannerEl(type || "CIVILIZATION_RANDOM", { u: 3 }), h("h3", c ? c.name : "Random civilization")),
          c ? h("div.leader-cards", leaderCard(null), c.leaders.map((l) => leaderCard(st.leaders[l]))) : who,
        ),
      ),
      c ? about : null,
    );
    civInfo.scrollTop = 0;
    pickLeader("");
  };
  // A list's selected entry's help, as the select's tooltip.
  const helpTip = (list, el) => () => {
    const e = list.find((x) => x.type === el.value);
    return e ? [h("div.tip-title", e.name), e.help ? h("div.tip-effects", markup(e.help)) : h("div.dim", "No description.")] : null;
  };
  // A new seed each time the screen opens; the dice rolls another.
  const roll = () => String(Math.floor(Math.random() * 1e6));
  const seed = h("input", { type: "number", id: "ng-seed", min: 0, max: 4294967295, value: roll(), oninput: () => nameHint() });
  const dice = h("button.small", { type: "button", title: "A random seed", onclick: () => ((seed.value = roll()), nameHint()) }, "⚄");
  const opponents = h("input", { type: "number", id: "ng-opponents", min: 1, max: st.max_opponents, value: d.opponents });
  const world = select("world", st.worlds, d.world);
  const speed = select("speed", st.speeds, d.speed);
  const handicap = select("handicap", st.handicaps, d.handicap);
  const climate = select("climate", st.climates, d.climate);
  const sea = select("sea_level", st.sea_levels, d.sea_level);
  const mapScript = select("map_script", st.map_scripts, d.map_script);
  for (const [el, list] of [[mapScript, st.map_scripts], [world, st.worlds], [speed, st.speeds], [handicap, st.handicaps], [climate, st.climates], [sea, st.sea_levels]]) tip(el, helpTip(list, el));
  const name = h("input", { type: "text", id: "ng-name", pattern: "[A-Za-z0-9_.\\-]{1,64}", title: "The game's directory under the saves directory" });
  // The name a game gets without one (transport/mod.rs).
  const nameHint = () => (name.placeholder = `game-${seed.value}`);
  nameHint();
  const options = h(
    "div.checks",
    st.options.map((o) => h("label", { tip: [h("div.tip-title", o.name), o.help ? h("div.tip-effects", markup(o.help)) : h("div.dim", "No description.")] }, h("input", { type: "checkbox", value: o.type, checked: d.options.includes(o.id) }), ` ${o.name}`)),
  );
  const victories = h(
    "div.checks",
    st.victories.map((v) => h("label", { tip: v.help ? [h("div.tip-title", v.name), h("div.tip-effects", markup(v.help))] : null }, h("input", { type: "checkbox", value: v.type, checked: !d.disabled_victories.includes(v.id) }), ` ${v.name}`)),
  );
  const spectate = h("input", { type: "checkbox", id: "ng-spectate" });
  const vanilla = h("input", { type: "checkbox", id: "ng-vanilla", checked: !!d.vanilla });
  const err = h("p.error");
  const note = h("p.dim#ng-war-note");
  const field = (label, el, extra = null) => h("label.field", h("span", label), el, extra);
  const form = h(
    "div.newgame",
    h("div.ng-civ", h("div.ng-civ-col", h("h4", "Civilization"), civList, civ, leader), civInfo),
    h("h4", "World"),
    h(
      "div.fields",
      field("Opponents", opponents),
      field("Map type", mapScript),
      field("World size", world),
      field("Speed", speed),
      field("Difficulty", handicap),
      field("Climate", climate),
      field("Sea level", sea),
      field("Seed", h("div.inline", seed, dice)),
      field("Game name", name),
    ),
    h(
      "div.ng-more",
      h("details", h("summary", "Game options"), options),
      h("details", h("summary", "Victory conditions"), victories),
      h(
        "details#ng-debug",
        h("summary", "Debug"),
        h(
          "button#ng-war",
          {
            type: "button",
            title: "An AI game of these settings is played until two civilizations at war fight a battle with 3 or more units a side; you take over the attacked one just before the attack (the civilization: yours if chosen, else whichever is attacked)",
            onclick: () => modal?.run(warStart),
          },
          "Start at war (debug)",
        ),
      ),
      h(
        "label.check",
        { title: "An AI-only game watched with the whole map shown (the AI plays every civilization; the one chosen above is followed first): play, pause, step, follow a civilization, and flag bad play for a bug report from the top bar. It is the `ffh autoplay` game of these settings." },
        spectate,
        " Spectate the AI",
      ),
      h(
        "label.check",
        { title: "Vanilla experience: leaders speak only FFH2's own lines. Unticked, each civilization also has lines of its own for every other civilization." },
        vanilla,
        " Vanilla experience",
      ),
    ),
    err,
    note,
  );
  pickCiv(civ.value);
  const setupOf = () => {
    const setup = {
      seed: Number(seed.value),
      opponents: Number(opponents.value),
      world: world.value,
      speed: speed.value,
      handicap: handicap.value,
      climate: climate.value,
      sea_level: sea.value,
      map_script: mapScript.value,
      options: [...options.querySelectorAll("input:checked")].map((i) => i.value),
      disabled_victories: [...victories.querySelectorAll("input:not(:checked)")].map((i) => i.value),
    };
    if (civ.value) setup.civ = civ.value;
    if (leader.value) setup.leader = leader.value;
    if (vanilla.checked) setup.vanilla = true;
    return setup;
  };
  const start = async (m) => {
    if (!(await confirmLeave())) return;
    const setup = setupOf();
    err.textContent = "";
    try {
      if (spectate.checked) setup.observe = true;
      await api.session("new", name.value ? { setup, name: name.value } : { setup });
      m.close("started");
      emit("game-started", { spectate: spectate.checked });
    } catch (e) {
      err.textContent = errorText(e);
    }
  };
  // The war start plays an AI-only game for a few hundred turns: seconds, up to a minute on a big
  // map; its turn comes in the status (`war_search`) meanwhile. It is always played, never
  // spectated.
  const warStart = async (m) => {
    if (!(await confirmLeave())) return;
    const setup = setupOf();
    const warBtn = form.querySelector("#ng-war");
    if (warBtn) warBtn.disabled = true;
    const what = "Playing an AI game until two civilizations at war fight with 3 or more units a side";
    err.textContent = "";
    note.textContent = `${what}…`;
    const timer = setInterval(() => {
      const t = S.status?.war_search?.turn;
      if (t !== undefined && t !== null) note.textContent = `${what}: turn ${t}…`;
    }, 250);
    try {
      const reply = await api.session("war_start", name.value ? { setup, name: name.value } : { setup });
      m.close("started");
      emit("game-started", { war: reply.r.war });
    } catch (e) {
      err.textContent = errorText(e);
    } finally {
      clearInterval(timer);
      note.textContent = "";
      if (warBtn) warBtn.disabled = false;
    }
  };
  const modal = openModal({
    title: "New game",
    body: [form],
    tag: noGame || !dismissible ? NEWGAME_REQUIRED : "newgame",
    wide: true,
    className: "newgame-screen",
    dismissible,
    buttons: [
      { label: "Load a game…", onClick: () => loadScreen() },
      { label: "Start", primary: true, onClick: start },
    ],
  });
  return modal;
}

/** A save's turn, when its name tells it: an autosave `auto/T0061`, `auto/start` (turn 0), or a
 *  save named as the save dialog names it (`turn-12`); else null. */
export function saveTurn(name) {
  const m = /(?:^|\/)T(\d+)$/.exec(name) ?? /^turn-(\d+)$/.exec(name);
  if (m) return Number(m[1]);
  return /(?:^|\/)start$/.test(name) ? 0 : null;
}

/** "just now", "5 min ago", "3 h ago", "yesterday", else the date; "" without a time. */
export function whenText(secs, now = Date.now()) {
  if (secs === null || secs === undefined) return "";
  const ago = Math.max(0, now / 1000 - secs);
  if (ago < 60) return "just now";
  if (ago < 3600) return `${Math.floor(ago / 60)} min ago`;
  if (ago < 86400) return `${Math.floor(ago / 3600)} h ago`;
  if (ago < 172800) return "yesterday";
  return new Date(secs * 1000).toLocaleDateString(undefined, { year: "numeric", month: "short", day: "numeric" });
}

/** Before a game replaces the one being played (Load, New game): asks "Leave the current
 *  game?" (Cancel focused); true to go ahead. Not asked without a game, in an observed (AI-only)
 *  game, or once the game is over, crashed or stuck. */
export async function confirmLeave() {
  const st = S.status;
  if (!S.view || !st || observing(st) || ["no_game", "over", "crashed", "stuck"].includes(st.phase)) return true;
  const auto = saveTurn(saveNameOfPath(st.game?.autosave) ?? "");
  const text = auto !== null ? `Moves since the last autosave (turn ${auto}) are lost.` : "Moves since the last autosave are lost.";
  const v = await ask("Leave the current game?", text, [
    { label: "Leave", value: "leave", primary: true, careful: true },
    { label: "Cancel", value: null },
  ], { tag: "leave" });
  return v === "leave";
}

/** The load screen: every game (the current one first, then the most recently saved) with its
 *  saves, newest first; the autosaves folded under the newest one. */
export async function loadScreen() {
  const m = openModal({ title: "Load a game", body: [h("p.dim", "…")], tag: "load", wide: true, className: "load-screen", buttons: [{ label: "Close", value: null }] });
  let r;
  try {
    r = (await api.session("saves")).r;
  } catch (e) {
    m.setBody(h("p.warn", errorText(e)));
    return m.done;
  }
  const err = h("p.error");
  // One load at a time: a double click sends one request (P5 review).
  let loading = false;
  const load = async (name) => {
    if (loading) return;
    loading = true;
    const buttons = [...m.el.querySelectorAll("button.save")];
    buttons.forEach((b) => (b.disabled = true));
    err.textContent = "";
    try {
      if (!(await confirmLeave())) return;
      await api.session("load", { name });
      m.close("loaded");
      emit("game-started");
    } catch (e) {
      err.textContent = errorText(e);
    } finally {
      loading = false;
      if (!m.closed) buttons.forEach((b) => (b.disabled = false));
    }
  };
  const newest = (g) => Math.max(-1, ...g.saves.map((s) => s.modified ?? -1));
  const order = (a, b) => (b.modified ?? -1) - (a.modified ?? -1) || (saveTurn(b.name) ?? -1) - (saveTurn(a.name) ?? -1) || b.name.localeCompare(a.name);
  const games = [...r.games].sort((a, b) => (a.game === r.current ? -1 : b.game === r.current ? 1 : newest(b) - newest(a) || a.game.localeCompare(b.game)));
  const row = (g, s) => {
    const turn = saveTurn(s.name);
    const label = s.auto ? (s.name === "auto/start" ? "Game start" : "Autosave") : s.name;
    const when = s.modified ? new Date(s.modified * 1000).toLocaleString() : "";
    return h(
      "button.save",
      { "data-save": `${g.game}/${s.name}`, title: `${s.path}${when ? `\n${when}` : ""}`, onclick: () => load(`${g.game}/${s.name}`) },
      h("span.save-name", label, s.auto ? h("span.badge", "auto") : null),
      h("span.save-turn", turn !== null ? `Turn ${turn}` : ""),
      h("span.save-when", whenText(s.modified)),
    );
  };
  const list = games.map((g) => {
    const mine = [...g.saves].filter((s) => !s.auto).sort(order);
    const auto = [...g.saves].filter((s) => s.auto).sort(order);
    const count = `${mine.length} save${mine.length === 1 ? "" : "s"}, ${auto.length} autosave${auto.length === 1 ? "" : "s"}`;
    return h(
      "section.save-game",
      h("div.save-game-head", h("h4", g.game), g.game === r.current ? h("span.badge", "current") : null, h("span.dim.save-count", count)),
      g.saves.length
        ? h(
            "div.save-rows",
            mine.map((s) => row(g, s)),
            auto.length ? row(g, auto[0]) : null,
            auto.length > 1 ? h("details.save-more", h("summary", `${auto.length - 1} older autosave${auto.length === 2 ? "" : "s"}`), h("div.save-rows", auto.slice(1).map((s) => row(g, s)))) : null,
          )
        : h("p.dim", "No saves."),
    );
  });
  m.setBody(err, list.length ? list : h("p.dim", "No saved games yet: start a new game; it autosaves every turn."), h("p.dim.save-root", `Saves directory: ${r.root}`));
  return m.done;
}

/** The save dialog. */
export function saveDialog() {
  const name = h("input", { type: "text", id: "save-name", value: `turn-${S.status?.turn ?? 0}`, pattern: "[A-Za-z0-9_.\\-]{1,64}" });
  const err = h("p.error");
  const save = async (m) => {
    const wanted = name.value;
    err.textContent = "";
    try {
      // A save of this game by that name is replaced: asked first (the load screen's listing).
      let exists = false;
      try {
        const r = (await api.session("saves")).r;
        exists = !!r.games.find((g) => g.game === r.current)?.saves.some((s) => !s.auto && s.name === wanted);
      } catch (e) {
        console.warn("saves:", e);
      }
      if (exists) {
        const v = await ask("Replace the save?", `Replace the save ${wanted}?`, [
          { label: "Replace", value: "replace", primary: true, danger: true },
          { label: "Cancel", value: null },
        ], { tag: "replace-save" });
        if (v !== "replace") return;
      }
      await api.session("save", { name: wanted });
      toast(`Saved: ${wanted}`);
      m.close("saved");
    } catch (e) {
      err.textContent = errorText(e);
    }
  };
  const m = openModal({
    title: "Save the game",
    body: [h("label.field", h("span", "Name"), name), h("p.dim", "Letters, digits, '.', '_' and '-'. Saved in the game's directory."), err],
    tag: "save",
    buttons: [
      { label: "Save", primary: true, onClick: save },
      { label: "Cancel", value: null },
    ],
  });
  // Enter is the Save button (one request at a time, as a click).
  name.addEventListener("keydown", (ev) => ev.key === "Enter" && m.el.querySelector(".modal-buttons button.primary")?.click());
  name.select();
  return m;
}

// ---------------------------------------------------------------------------------------------
// The end: game over, crash, stuck.

/** The game-over screen: winner, victory type, scores. */
export function gameOver(st) {
  const over = st.over ?? {};
  const mine = me();
  // The winners: several teams at Armageddon's end (`winner_teams`), one otherwise.
  const winners = over.winner_teams?.length ? over.winner_teams : over.winner_team !== null && over.winner_team !== undefined ? [over.winner_team] : [];
  const won = !!mine && winners.includes(mine.team);
  const title = won ? "Victory!" : mine?.alive === false ? "Your civilization has fallen" : "The game is over";
  const rows = [];
  if (mine) rows.push({ name: `${mine.name} (you)`, score: mine.score, alive: mine.alive, mine: true });
  for (const p of S.players.values()) if (isCivilization(p)) rows.push({ name: p.name, score: p.score, alive: p.alive });
  rows.sort((a, b) => b.score - a.score);
  const names = winners.map((t) => (t === mine?.team ? "you" : teamName(t)));
  const result = [
    !winners.length ? "No winner" : won && winners.length === 1 ? "You win" : `Winner${winners.length > 1 ? "s" : ""}: ${names.join(", ")}`,
    over.victory !== null && over.victory !== undefined ? `${dname("VictoryType", over.victory)} victory` : null,
    `turn ${st.turn}`,
  ].filter(Boolean).join(" · ");
  // Your flag as it hangs over the map, or the older skins' banner.
  const flag = !mine ? null : hd2dSkin() ? pennantFlag(civShortName(mine.player), playerColor(mine.player)) : bannerEl(tname("CivilizationType", mine.civ), { u: 6, title: dname("CivilizationType", mine.civ) });
  return openModal({
    title,
    tag: "over",
    scene: won ? "court" : "eclipse",
    wide: true,
    className: `game-over${won ? " won" : ""}`,
    body: [
      h(
        "div.over-head",
        flag,
        h("div", h("div.over-result", result), over.summary ? h("p.dim", over.summary) : null),
      ),
      h("table.scores", h("tr", h("th", "Player"), h("th.num", "Score")), rows.map((r) => h("tr", { class: r.mine ? "mine" : r.alive ? "" : "dead" }, h("td", r.alive ? r.name : `${r.name} · eliminated`), h("td.num", scoreText(r.score))))),
    ],
    buttons: [
      { label: "New game", primary: true, onClick: () => newGame() },
      { label: "Load…", onClick: () => loadScreen() },
      { label: "View the map", value: null },
    ],
  });
}

/** The crash screen (design §2.8): the message and the bug report with the replay command. */
export function crashScreen(st) {
  const c = st.crash ?? {};
  const auto = saveNameOfPath(c.autosave);
  const report = [`ffh-play crash: ${c.message ?? "?"}`, `at ${c.location ?? "?"}`, `autosave: ${c.autosave ?? "-"}`, `journal: ${c.journal ?? "-"}`, `repro: ${c.repro ?? "-"}`].join("\n");
  const pre = h("pre.report", report);
  const copy = h("button.small", { onclick: () => navigator.clipboard?.writeText(report).then(() => toast("Copied.")).catch(() => toast("Select the text to copy it.", "error")) }, "Copy");
  return openModal({
    title: "The game crashed",
    tag: "crash",
    wide: true,
    dismissible: false,
    body: [h("p", "A rules error stopped the game. The server is still up: load the last autosave to go on, and please report the bug with the text below."), pre, copy],
    buttons: [
      auto ? { label: "Load the autosave", primary: true, onClick: async (m) => {
        try {
          await api.session("load", { name: auto });
          m.close("loaded");
          emit("game-started");
        } catch (e) {
          toast(errorText(e), "error");
        }
      } } : null,
      { label: "Load…", onClick: () => loadScreen() },
      { label: "New game", onClick: () => newGame() },
    ].filter(Boolean),
  });
}

/** The stuck screen: the watchdog stopped a turn that did not finish. */
export function stuckScreen(st) {
  return openModal({
    title: "The turn did not finish",
    tag: "stuck",
    wide: true,
    dismissible: false,
    body: [h("p", "The AI turns ran too long without finishing (a rules or AI bug). Load an autosave to go on."), h("pre.report", String(st.stuck ?? ""))],
    buttons: [
      { label: "Load…", primary: true, onClick: () => loadScreen() },
      { label: "New game", onClick: () => newGame() },
    ],
  });
}

// ---------------------------------------------------------------------------------------------
// Help and testing tools.

/** The keys. Most are Civ4's (the action hotkeys come from the game's XML, as each button's
 *  tooltip shows); ffh-play adds W A S D held to scroll (Civ4's W, A, S and D orders are on their
 *  buttons), Q / E to zoom (Civ4's Q quarry and E explore are on their buttons), Tab / Shift+Tab to
 *  cycle the units (Civ4's W; in Civ4 Tab is chat), F to flag a plot while watching the AI, F5,
 *  F9, Ctrl+1/2/3/4 and ?. The on-screen list says what each key does, not where it came from. */
function keysTable() {
  const touch = [
    ["Touch", ""],
    ["Tap", "select units (tap again for the next group, then your city there), open your city, or inspect a tile"],
    ["Tap a tile, tap it again", "with units selected that can move: first tap previews the path (turns, combat odds), second tap moves; on your own units the preview's Select these units button selects them instead, as does the second tap when there is no path"],
    ["Drag, pinch", "pan and zoom the map; tap the minimap to center"],
    ["☰, ▾, ×", "screens and files; collapse the unit panel; deselect"],
    ["+, ↑", "in the city screen: add a build to the end of the queue; put a queued build first"],
  ];
  // A game controller on a phone (gamepad.js): Xbox labels (on a PlayStation pad A is Cross, B
  // Circle, X Square, Y Triangle).
  const pad = [
    ["Controller", ""],
    ["Any button", "turn the controller on; a tap on the screen turns it off"],
    ["Left stick, D-pad", "move the map cursor; navigate buttons in dialogs and menus; in a list, stays in the list"],
    ["Right stick", "pan the map; scroll in dialogs"],
    ["A", "at the cursor: select units, open your city, or inspect a tile; with units selected that can move, move or attack (also onto your own units or city, unless there is no path; B deselects first to select them), and on their own tile select the next group, then open your city there; during tile targeting, confirm. In a dialog: press the button"],
    ["B", "back: cancel tile targeting, close a dialog, or deselect"],
    ["X", "skip unit (with none selected: end the turn when no units need orders); in a dialog or on the interface: show or hide the focused button's details"],
    ["Y", "open the selection's orders; with nothing selected, the interface's buttons (B returns to the map)"],
    ["LB / RB", "previous / next unit"],
    ["LT / RT", "zoom out / in"],
    ["Stick click", "open the battle marked on the cursor's tile; otherwise center on the selection"],
    ["Start", "end the turn"],
    ["Back", "open menu"],
    ["Button prompts", "the bottom of the map shows what each button does now"],
  ];
  const keys = [
    ...(coarse() ? touch : []),
    ...(coarse() ? pad : []),
    ["Mouse", ""],
    ["Left click", "select units (click again for the next group), open your city, or inspect a tile"],
    ["Right click", "move or attack with the selected units; hold Shift to add waypoints (sent when Shift is released)"],
    ["Drag, wheel, arrows, + −", "pan and zoom the map; click the minimap to center"],
    ["W A S D (held)", "scroll the map"],
    ["Q / E", "zoom out / in"],
    ["Ctrl+← / Ctrl+→", "turn the map view a quarter turn left / right"],
    ["Turn and selection", ""],
    ["Enter", "the next unit waiting for orders; when none waits (the End turn button glows), end the turn"],
    ["Shift+Enter", "end the turn whatever waits, without the checks"],
    ["Space", "with no unit selected, end the turn when none waits"],
    ["Tab / Shift+Tab", "the next / previous unit waiting: a stack whose units cannot all move is skipped; when it wraps, the automated units move"],
    ["C", "center on the selection"],
    ["Home / End", "the next / previous city (in the city screen: its next / previous city)"],
    ["F10", "the capital's city screen"],
    ["Esc", "cancel a tile pick, close a dialog, deselect"],
    ["Orders", ""],
    ["Space", "skip the turn"],
    ["F / H", "fortify (sleep for units that cannot) / heal; sentry is on its button"],
    ["B", "found a city (bombard for siege units)"],
    ["G then click, Alt+R", "go to a tile (Shift-click: add waypoints, sent when Shift is released) / build a route to it"],
    ["R, I, M, …", "the worker's builds: road, farm, mine, … (each button shows its key)"],
    ["L / U / Shift+U", "load / unload / unload all"],
    ["Shift+P", "pillage a Trading Post"],
    ["Del / Backspace", "delete the units (asks first) / cancel the orders"],
    ["Screens", ""],
    ["F1 / F2 / F3 / F4", "cities / finances (the sliders) / civics / diplomacy and trade"],
    ["F5", "military: your groups, armies, fleets and garrisons"],
    ["Shift+F5", "trade: your routes, their pay and caravans, the routes into your cities"],
    ["F6 / F7", "the tech tree / religion"],
    ["F9", "governors: who runs your cities, their roles, priorities and empire orders"],
    ["Ctrl+S / Ctrl+L", "save / load"],
    ["Ctrl+1 / 2 / 3 / 4 / 5", "map layer: terrain / political / yields / sea / trade"],
    ["?", "this help"],
    ["Watching the AI", ""],
    ["F", "flag the tile under the mouse: record it for a bug report (the turn, the units, the replay commands)"],
    ["Enter (an observed game)", "play the next turn"],
  ];
  return h("table.kv.keys", keys.map(([k, v]) => (v ? h("tr", h("th", keyCaps(k)), h("td", v)) : h("tr", h("th.group", { colSpan: 2 }, k)))));
}

/** The names in the keys' list that are keys (or a controller's or the screen's buttons); the
 *  other words (`Left click`, `Drag`) are gestures. */
const KEY_NAMES = /^([A-Z?+−←→↑☰▾×]|[1-9]|F\d+|Ctrl|Shift|Alt|Enter|Space|Tab|Home|End|Esc|Del|Backspace|L[BT]|R[BT]|Start|Back)$/;

/** `text` ("Ctrl+S / Ctrl+L") with each key in it drawn as a key cap. */
const keyCaps = (text) => text.split(/(\s+|[,/]|(?<=\w)\+)/).map((w, i, all) => (KEY_NAMES.test(w) && !(w === "+" && /\w/.test(all[i - 1] ?? "")) ? h("kbd", w) : w));

/** The first help topic: the turn's loop in a few bare lines (the keys checked against main.js
 *  `onKey` and the XML hotkeys: B found, Enter the next unit or the end of the turn). */
function howToPlay() {
  const touch = coarse();
  const lines = [
    touch ? "Tap a unit to select it." : "Click a unit to select it.",
    touch ? "Tap a tile to see the way there; tap it again to move or attack." : "Right-click a tile to move or attack there.",
    "The selected unit's orders are buttons on its panel; each button's tooltip shows its key.",
    "A settler founds a city with its Build City order (B).",
    "Choose research when asked; the research button in the top bar changes it.",
    `Choose what each city builds when asked; ${touch ? "tap" : "click"} a city to open its screen.`,
    touch ? "End turn ends the turn. A unit waiting for orders is selected first." : "End turn (Enter) ends the turn. While a unit waits for orders, Enter selects it instead.",
    "The advisors are on the rail at the right of the map (on a phone: in the ☰ menu): research, techs, cities, civics, religion, military, governors, diplomacy.",
    "The top bar: the turn; gold and its change per turn; research, its progress and the turns left; the Inspired techs; the commerce rates; the Armageddon counter; mana; the score, your share of the world.",
    touch ? "Every number and button has a tooltip." : "Point at a number, a button or a tile for its tooltip.",
    "A dialog's (i) button opens the help at its topic.",
    touch ? "Controls lists every gesture and button." : "Keys lists every key.",
  ];
  return h("ul.how-to-play", lines.map((l) => h("li", l)));
}

addHelp({ id: "play", group: "Playing", title: "How to play", order: -1, body: () => howToPlay() });
addHelp({ id: "keys", group: "Playing", title: coarse() ? "Controls" : "Keys", order: 0, body: () => keysTable() });

/** The help display at its first topic, How to play (the ? button and key); Keys is next. */
export function keysHelp() {
  return openHelp("play");
}

/** A box for raw protocol requests (design §5.1 "Rules-testing tools"). */
export function rawRequest() {
  const box = h("textarea.raw", { rows: 4, spellcheck: false }, '{"k":"q","q":"pending"}');
  const out = h("pre.report");
  const send = async () => {
    try {
      out.textContent = JSON.stringify(await api.send(JSON.parse(box.value)), null, 2);
    } catch (e) {
      out.textContent = String(e.message ?? e);
    }
    emit("kick");
  };
  return openModal({ title: "Raw request", tag: "raw", wide: true, body: [box, out], buttons: [{ label: "Send", primary: true, onClick: send }, { label: "Close", value: null }] });
}


/** Permanent specialty: the offer is saved by the engine, including when set aside. */
export async function openSpecialty(city) {
  let selected = null;
  const buttons = [];
  const updateActions = () => m.setButtons([
    { label: "Confirm perk", primary: true, careful: true, disabled: selected === null,
      onClick: async () => {
        if (selected === null) return;
        const reply = await run({ c: "choose_specialty", city: city.city, option: selected });
        if (reply) m.close("chosen");
      },
    },
    { label: "Later this turn", value: "later", title: "The turn cannot end until this choice is made." },
  ]);
  for (const o of city.options) {
    const button = h("button.option", {
      "data-specialty": o.option, "aria-pressed": "false",
      onclick: () => {
        if (m.busy) return;
        selected = o.option;
        for (const b of buttons) {
          const chosen = b === button;
          b.classList.toggle("chosen", chosen);
          b.setAttribute("aria-pressed", String(chosen));
        }
        updateActions();
      },
    }, perkView(o));
    buttons.push(button);
  }
  const m = openModal({ title: `${city.name}: choose a city perk`,
    body: [h("p", "Select one permanent effect, then confirm. The city keeps its perk when captured. Choose before ending this turn."), h("div.options", buttons)],
    // Initial focus stays on the dialog: Enter cannot accidentally commit a permanent choice.
    buttons: [{ label: "Confirm perk", primary: true, careful: true, disabled: true }, { label: "Later this turn", value: "later" }],
    tag: "specialty",
  });
  updateActions();
  return m.done;
}
