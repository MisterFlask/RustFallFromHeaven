// Diplomacy (design §5.1 "Diplomacy minimum", §7 P6; Civ4's foreign advisor, F4): the players you
// met (leader, civilization, war or peace, open borders, pacts, vassals, attitude, score), your
// deals with them, declaring war (`declare_war`), and the trade screen: what each side can give
// (the `trade` query, C++ `buildTradeTable`, refusals greyed), a deal put together from both
// tables and offered (`propose_deal`), which the AI accepts or declines at once; each item shows
// the points the AI puts on it, and under the tables the totals and the answer the proposal will
// get (the `trade_answer` query), both kept bare (CLAUDE.md, "Rules text and tooltips"); a gift
// (only your side) or a demand (only theirs) says what it does (ffh-core `tribute`), and your
// standing deals can be cancelled after their first turns (`cancel_deal`). Each leader shows
// their portrait (portraits.js).
//
// Leaders speak as in Civ4's diplomacy screen (`speech` query, view/speech.rs: FfH2's lines for
// each leader, by attitude): the trade screen opens with the leader's greeting (or its refusal to
// talk) and answers each proposal (accepted: thanks for a gift, peace, or a deal welcomed;
// declined: no peace, a demand rejected, or a deal refused). The moments when a leader contacts
// you (first contact, a war declared on you) open the leader screen on their own (the view's
// `moments_next`, `moments` query).

import * as api from "./api.js";
import { S, dname, tname, teamCivs, teamLeader, tradeItemLabel, tradeRefusal, DUAL_ITEMS, me, scoreText, fairShareText, inForeignAffairs } from "./state.js";
import { h, errorText, typeIconOf } from "./dom.js";
import { hd2dSkin, isoIcon, isoCivicIcon } from "./isoui.js";
import { openModal, ask } from "./modals.js";
import { infoTip, leaderTip, traitsText, partsList } from "./infotips.js";
import { tip } from "./tips.js";
import { calcText } from "./calc.js";
import { run } from "./commands.js";
import { openTroops, troopsLabel } from "./crusade.js";
import { openVassals } from "./vassals.js";
import { leaderPortrait, playerPortrait, besideLeader, PORTRAIT } from "./portraits.js";
import { keywordChips, chippedLine, chippedLines, remindersNode } from "./keywords.js";
import { keywordReminders } from "./engagements.js";
import { offersWar, offersRaid, relation as raidRelation, raidQuestion, warEscalates } from "./raid_war_view.js";
import { KEYWORD as CB_KEYWORD, rowLines as cbRowLines, questionLines as cbQuestionLines, declaredOnYou } from "./casus_belli_view.js";

/** The players screen. */
export async function openDiplomacy() {
  const m = openModal({ title: "Foreign affairs", body: [h("p.dim", "…")], tag: "diplomacy", wide: true, buttons: [{ label: "Close", value: null }] });
  const load = async () => {
    let r;
    try {
      r = await api.query("players");
    } catch (e) {
      return m.setBody(h("p.warn", errorText(e)));
    }
    if (m.closed) return;
    const rows = r.players
      .filter(inForeignAffairs)
      // The fallen last.
      .sort((a, b) => b.alive - a.alive)
      .map((p) => {
        const civ = dname("CivilizationType", p.civ);
        const nameplate = (who) => h("td", { tip: leaderTip(p.leader, p.leader_now, p.name) }, h("div.leader-cell", leaderPortrait(p.leader, { size: PORTRAIT.medium }), h("div", h("b", p.name), h("div.dim", who))));
        const row = { class: p.alive ? "" : "dead", "data-player": p.id, "data-realm": tname("CivilizationType", p.civ) };
        if (!p.alive) return h("tr", row, nameplate(`${civ} · eliminated`), h("td.fallen", { colSpan: 5 }));
        // A raid war (docs/RAIDS.md, 13.14): the keyword's chip and its state line.
        const rel = raidRelation(p);
        const war = rel.kind === "raid" ? h("span.warn.raid-war", { "data-raid-war": p.team }, keywordChips(p.raid_war.reminders), h("span.raid-state", ` · ${rel.state}`)) : rel.kind === "war" ? h("span.warn", "war") : "peace";
        const relation = [
          p.crusade_host ? h("b", "a crusade's Host") : null,
          war,
          rel.truce ? h("span.dim.truce", rel.truce) : null,
          p.open_borders ? "open borders" : null,
          p.defensive_pact ? "defensive pact" : null,
          p.vassal_of_us ? "your vassal" : null,
          p.our_master ? "your master" : null,
          !p.vassal_of_us && p.master !== null && p.master !== undefined ? `vassal of ${p.master_name ?? "another"}` : null,
        ].filter(Boolean);
        // A team of several players (the Mercurians and their founder) names the others in it.
        const allies = [...(p.team === me()?.team ? ["you"] : []), ...r.players.filter((q) => q.team === p.team && q.id !== p.id && q.alive).map((q) => q.name)];
        const who = allies.length ? `${civ} · allied with ${new Intl.ListFormat("en").format(allies)}` : civ;
        const attitude = h("td.mood", { "data-mood": tname("AttitudeType", p.attitude), tip: p.attitude !== null ? () => attitudeTip(p) : null }, p.attitude !== null ? h("span.calc", dname("AttitudeType", p.attitude)) : "–");
        // Your deals with them; one may be cancelled after its first turns (a peace treaty ends then).
        const deals = p.deals.map((d) => {
          const text = `${d.we_give.map(tradeItemLabel).join(", ") || "nothing"} ⇄ ${d.they_give.map(tradeItemLabel).join(", ") || "nothing"}`;
          const peace = [...d.we_give, ...d.they_give].some((it) => tname("TradeableItem", it.item) === "TRADE_PEACE_TREATY");
          const action = d.cancelable
            ? h("button.link.small", { "data-cancel-deal": d.deal, onclick: () => cancelDeal(text, d.deal).then(load) }, "Cancel")
            : d.permanent
              ? h("span", { "data-permanent": d.deal, title: d.permanent }, "permanent")
              : d.cancel_in > 0
                ? h("span", `${peace ? "ends" : "cancellable"} in ${d.cancel_in} turn${d.cancel_in === 1 ? "" : "s"}`)
                : null;
          return h("div", { "data-deal": d.deal }, text, h("div.deal-terms", `since turn ${d.turn}`, action ? [" · ", action] : null));
        });
        const rivalVassal = !p.vassal_of_us && p.master !== null && p.master !== undefined;
        return h(
          "tr",
          row,
          nameplate(who),
          h("td.relations", relation.flatMap((x, i) => (i ? [", ", x] : [x])), cbRowNodes(p), capitalLine(p), deals.length ? h("div.treaties.dim", deals) : null),
          attitude,
          h("td.alignment", p.alignment !== null && p.alignment !== undefined ? dname("AlignmentType", p.alignment) : h("span.dim", "–"), h("div.dim", p.state_religion !== null && p.state_religion !== undefined ? dname("ReligionType", p.state_religion) : "no state religion")),
          h("td.num", h("span.score-label", "Score "), scoreText(p.score)),
          h(
            "td.actions",
            p.contact
              ? h("button.small", { "data-trade": p.id, onclick: () => openTrade(p.id, p.name).then(load) }, "Trade…")
              : p.crusade_host
                ? h("span.dim", { title: "A crusade's Host fights its crusade only: see the Crusades advisor" }, "crusade")
                : rivalVassal
                  ? h("span.dim", { title: `Diplomacy with a vassal goes through its master (${p.master_name})` }, `via ${p.master_name}`)
                  : h("span.dim", "no contact"),
            p.vassal_of_us
              ? h("button.small", { "data-manage-vassal": p.id, onclick: () => openVassals().then(load) }, "Manage…")
              : null,
            p.capitulation?.demand ? demandButton(p, load) : null,
            offersWar(p) ? h("button.small.danger", { "data-war": p.team, onclick: () => declareWar(p).then(load) }, "Declare war") : null,
            offersRaid(p) ? raidButton(p, load) : null,
          ),
        );
      });
    const my = me();
    const you = my
      ? h(
          "p.dim",
          `You: ${my.alignment !== null && my.alignment !== undefined ? dname("AlignmentType", my.alignment) : "no alignment"}, ${my.state_religion !== null && my.state_religion !== undefined ? `${dname("ReligionType", my.state_religion)} as state religion` : "no state religion"}; score ${scoreText(my.score)}${my.civs_alive ? ` (a fair share is ${fairShareText(my.civs_alive)})` : ""}.`,
        )
      : null;
    // Your own traits, in words: they change in a game, and you have no row in the table.
    const traits = my ? traitsText(r.my_leader) : null;
    m.setBody(
      you,
      traits ? h("p.dim.my-traits", { tabIndex: 0, tip: leaderTip(my.leader, r.my_leader, my.name) }, traits) : null,
      rows.length
        ? h("table.scores.diplo", h("tr", h("th", "Leader"), h("th", "Relations and deals"), h("th", "Attitude"), h("th", "Alignment"), h("th.num", "Score"), h("th", "Actions")), rows)
        : h("p.dim", "You have not met anyone yet."),
    );
  };
  load();
  return m.done;
}

/** The parties a war brings in for certain, by the vassal rules (`against` and `join`: the
 *  view's labels): `At war with you as well: the Svartalfar, Malakim.` and `Your vassals join: the
 *  Bannor.` */
export function warPartyLines(against, join) {
  const out = [];
  if (against?.length) out.push(`At war with you as well: ${against.join(", ")}.`);
  if (join?.length) out.push(`Your vassals join: ${join.join(", ")}.`);
  return out;
}

/** Why player `p` feels as it does about you (the `players` query's `attitude_parts`, which sum to
 *  its `attitude_score`), and what the next better attitude takes. */
function attitudeTip(p) {
  const parts = p.attitude_parts ?? [];
  const sign = (n) => (n > 0 ? `+${n}` : `${n}`);
  return [
    h("div.tip-title", `${p.name}: ${dname("AttitudeType", p.attitude)} towards you`),
    partsList([{ rows: parts }]) ?? h("div.dim", "Nothing for or against you."),
    p.attitude_score !== null && p.attitude_score !== undefined ? h("div.tip-hint", `Total ${sign(p.attitude_score)}${p.attitude_next !== null && p.attitude_next !== undefined ? `; at ${sign(p.attitude_next)} they would be ${dname("AttitudeType", p.attitude + 1)}` : ""}.`) : null,
  ];
}

/** The human's side of the conversation: Civ4's USER_DIPLO_* lines. */
const SAY = {
  trade: "Let's make a deal…",
  exit: "Farewell.",
  warResponse: "So be it.",
};

/** What player `p`'s leader says (the `speech` query): for `comment` (an AI_DIPLOCOMMENT_* name),
 *  or with none what it says when you contact it, its greeting or its refusal to talk. Returns
 *  `{comment, text}`, or null when the query fails. */
export async function speech(p, comment = null) {
  try {
    return await api.query("speech", { with: p, comment, salt: Math.floor(Math.random() * 2 ** 31) });
  } catch {
    return null;
  }
}

/** A leader speaking: the large portrait, name, civilization and mood, and the line in quotes;
 *  `say(text)` changes the line. */
export function leaderHead(p, text) {
  const pl = S.players.get(p);
  const quote = h("blockquote.leader-says", text ?? "…");
  const mood = pl && pl.attitude !== null && pl.attitude !== undefined ? ` · ${dname("AttitudeType", pl.attitude)}` : "";
  const who = `${pl ? dname("CivilizationType", pl.civ) : ""}${mood}`;
  const el = h(
    "div.leader-head",
    { "data-player": p, "data-realm": tname("CivilizationType", pl?.civ) },
    playerPortrait(p, { size: PORTRAIT.large }),
    h("div.leader-words", h("h3", pl?.name ?? `Player ${p}`), h("div.dim", who), quote),
  );
  return {
    el,
    say(t) {
      quote.textContent = t ?? "…";
    },
  };
}

/** The leader screen: player `p`'s leader says `text` and you answer with one of `replies`
 *  (`[{label, value}]`, Civ4's list of answers). Resolves with the chosen value (null: closed). */
export function openLeader(p, text, replies, { comment = null, note = null } = {}) {
  const head = leaderHead(p, text);
  const m = openModal({
    title: S.players.get(p)?.name ?? `Player ${p}`,
    body: [head.el, note, h("div.options.replies", replies.map((r) => h("button.option.reply", { "data-reply": r.value, onclick: () => m.close(r.value) }, r.label)))].filter(Boolean),
    tag: "leader",
    className: "leader",
    buttons: [],
  });
  if (comment) m.el.dataset.comment = comment;
  return m.done;
}

function offerIcon(item) {
  if (!hd2dSkin()) return null;
  const type = tname("TradeableItem", item.item);
  if (type === "TRADE_RESOURCES") return typeIconOf("bonus", item.data, 8);
  if (type === "TRADE_CIVIC") return isoCivicIcon(item.data, { px: 18 });
  const art = {
    TRADE_GOLD: "gold", TRADE_GOLD_PER_TURN: "finance", TRADE_MAPS: "map", TRADE_CITIES: "cities",
    TRADE_EMBARGO: "cancel", TRADE_WAR: "attack", TRADE_VASSAL: "civics", TRADE_OPEN_BORDERS: "diplomacy",
    TRADE_PEACE_TREATY: "diplomacy", TRADE_DEFENSIVE_PACT: "defense", TRADE_PEACE: "diplomacy", TRADE_PERMANENT_ALLIANCE: "diplomacy", TRADE_SURRENDER: "civics", TRADE_RELIGION: "religion", TRADE_TECHNOLOGIES: "research",
  };
  return art[type] ? isoIcon(art[type], { px: 18 }) : null;
}

// ---- leader moments ---------------------------------------------------------------------------

/** The next moment index this page has not shown (null: none seen yet in this game). */
let momentsNext = null;
let momentsRunning = false;
let momentsChecking = false;
let momentsAgain = false;
/** Bumped by another game: a reply for the last game is dropped. */
let momentsGame = 0;
const momentQueue = [];

/** Another game: its moments start afresh. */
export function resetMoments() {
  momentsNext = null;
  momentsAgain = false;
  momentsGame++;
  momentQueue.length = 0;
}

/** Shows the leader moments the view announces (`moments_next`). A page that opens a game shows
 *  only the moments of this turn and the last (a reload shows them again, as the turn report);
 *  older ones are history. */
export async function checkMoments() {
  // One request at a time: a view that arrives meanwhile asks again after it.
  if (momentsChecking) {
    momentsAgain = true;
    return;
  }
  momentsChecking = true;
  try {
    do {
      momentsAgain = false;
      const next = S.view?.moments_next;
      if (next === null || next === undefined) return;
      if (momentsNext !== null && next < momentsNext) momentsNext = 0;
      if (next === momentsNext) continue;
      const first = momentsNext === null;
      const game = momentsGame;
      let r;
      try {
        r = await api.query("moments", { since: first ? 0 : momentsNext });
      } catch {
        return; /* busy inside a decision: the next view asks again */
      }
      if (game !== momentsGame) {
        momentsAgain = true;
        continue;
      }
      momentsNext = r.next;
      const turn = S.view?.turn ?? 0;
      momentQueue.push(...r.entries.filter((e) => !first || e.t >= turn - 1));
      runMoments();
    } while (momentsAgain);
  } finally {
    momentsChecking = false;
  }
}

async function runMoments() {
  if (momentsRunning) return;
  momentsRunning = true;
  try {
    while (momentQueue.length) {
      const e = momentQueue.shift();
      const comment = tname("DiploCommentType", e.comment);
      if (comment === "AI_DIPLOCOMMENT_DECLARE_WAR") {
        // A raid war declared on you (docs/RAIDS.md, 13.14): the leader's words, and what it is.
        const note = S.players.get(e.player)?.raid_war ? h("p.warn.raid-note", keywordChips(keywordReminders(["KEYWORD_RAID_WAR"])), " declared on you.") : null;
        // A war of conquest declared on you (docs/RAIDS.md, section 14): whether it had a casus
        // belli, and your war weariness as the side defending.
        const declared = declaredOnYou(S.players.get(e.player));
        const cbNote = declared ? h("p.casus-belli-note", chippedLine(declared, keywordReminders([CB_KEYWORD]))) : null;
        const notes = [note, cbNote].filter(Boolean);
        await openLeader(e.player, e.text, [{ label: SAY.warResponse, value: "ok" }], { comment, note: notes.length > 1 ? h("div", notes) : notes[0] ?? null });
      } else {
        const v = await openLeader(e.player, e.text, [{ label: SAY.trade, value: "trade" }, { label: SAY.exit, value: "exit" }], { comment });
        if (v === "trade") await openTrade(e.player, null, { opening: e.text });
      }
    }
  } finally {
    momentsRunning = false;
  }
}

/** The tooltip of a trade item: what a resource, civic or religion does; null for the others. */
function itemTip(it) {
  const type = tname("TradeableItem", it.item);
  const kind = { TRADE_RESOURCES: "BonusType", TRADE_CIVIC: "CivicType", TRADE_RELIGION: "ReligionType" }[type];
  return kind ? infoTip(kind, it.data) : null;
}

async function declareWar(p) {
  // Who the war brings in for certain (the vassal rules: their vassals and yours), then what is
  // not certain (defensive pacts, which you do not see); what it costs with them (the memory of a
  // declared war, which fades: `They remember it: attitude toward you -1 (fades).`, and the
  // vassals that remember it too). In a raid war, that it becomes a war.
  const escalates = warEscalates(p);
  const lines = [
    escalates ? h("li.war-escalates", escalates) : null,
    ...warPartyLines(p.war_against, p.war_join).map((t) => h("li.war-parties", t)),
    // Casus belli (docs/RAIDS.md, section 14): its line, the keyword as its chip, and what the pacts do.
    ...chippedLines(cbQuestionLines(p), keywordReminders([CB_KEYWORD])).map((t) => h("li.casus-belli-line", t)),
    p.war_memory ? h("li.caution.war-memory", p.war_memory) : null,
  ].filter(Boolean);
  const v = await ask(`Declare war on ${teamCivs(p.team)}?`, besideLeader(p.team, h("ul", lines)), [
    { label: "Declare war", value: true, primary: true, danger: true },
    { label: "Cancel", value: null },
  ]);
  if (v) await run({ c: "declare_war", team: p.team });
}

/** The row's casus belli and standing lines (docs/RAIDS.md, section 14), under the relation. */
function cbRowNodes(p) {
  return cbRowLines(p).map((l) =>
    l.keyword ? h("div.casus-belli-line", { "data-casus-belli": p.team }, chippedLine(l.text, p.casus_belli?.reminders)) : h("div.war-standing", { "data-standing": p.team }, l.text),
  );
}

/** The row's line on an enemy's capital (docs/VASSALS.md, section 7): the turns held, with the
 *  calculation of the turns needed. */
function capitalLine(p) {
  const c = p.capitulation;
  return c ? h("div.capital-hold", { "data-capital-hold": p.team }, calcText("span", c.text, c.calc)) : null;
}

/** Foreign affairs' `Demand capitulation`, while your side holds their capital: disabled with its
 *  reason until it is due. */
function demandButton(p, load) {
  const d = p.capitulation.demand;
  return h(
    "button.small.primary",
    { "data-demand": p.team, disabled: !d.enabled, tip: () => (d.enabled ? d.lines.map((t) => h("div", t)) : h("div.warn.why", d.why)), onclick: () => demandCapitulation(p).then(load) },
    "Demand capitulation",
  );
}

async function demandCapitulation(p) {
  const v = await ask("Demand capitulation?", p.capitulation.demand.lines.map((t) => h("p", t)), [
    { label: "Demand capitulation", value: true, primary: true },
    { label: "Cancel", value: null },
  ]);
  if (v) await run({ c: "demand_capitulation", team: p.team });
}

/** The prompt of a capitulation that can be demanded now (`pending.capitulations[]`): demand it, be
 *  asked again next turn (`Later`), or not again while it stays due (`Fight on`). Also opened from the
 *  capital's ribbon on the map. */
export async function openCapitulation(due) {
  const v = await openModal({
    title: "Demand capitulation?",
    body: besideLeader(due.team, h("p", due.text), h("ul", due.lines.map((t) => h("li", t)))),
    buttons: [
      { label: "Demand capitulation", value: "demand", primary: true },
      { label: "Later", value: null, title: "Asks again next turn." },
      { label: "Fight on", value: "fight", title: "Does not ask again in this war. The demand stays on the city's ribbon and in Foreign affairs." },
    ],
    tag: "capitulation",
  }).done;
  if (v === "fight") S.fightOn.add(due.team);
  if (v === "demand") await run({ c: "demand_capitulation", team: due.team });
}

/** Foreign affairs' `Declare a raid` (docs/RAIDS.md, 13.14): disabled with the refusal's reason
 *  (red, first in its tooltip) when the rules refuse it. */
function raidButton(p, load) {
  const r = p.raid_declare;
  const why = r.enabled ? null : r.why;
  return h(
    "button.small.danger.raid",
    {
      "data-raid": p.team,
      disabled: !r.enabled,
      tip: () => [why ? h("div.warn.why", why) : h("div.tip-title", "Declare a raid"), remindersNode(r.reminders)].filter(Boolean),
      onclick: () => declareRaid(p).then(load),
    },
    "Declare a raid",
  );
}

/** The question of `Declare a raid`: the lines of this declaration (who is drawn in, the pacts,
 *  what it costs with them; the title says the head line), then the keyword's reminder in its own box,
 *  shown open (docs/PLAY_DESIGN.md 4.8: the rule is not restated in the lines). */
async function declareRaid(p) {
  const r = p.raid_declare;
  const [, ...rest] = raidQuestion(r);
  const lines = rest.map((t) => h(t === r.memory ? "li.caution.war-memory" : t === r.drawn ? "li.war-parties" : "li", t));
  const body = [besideLeader(p.team, h("ul", lines)), remindersNode(r.reminders)].filter(Boolean);
  const v = await ask(`Declare a raid on ${teamCivs(p.team)}?`, body, [
    { label: "Declare a raid", value: true, primary: true, danger: true },
    { label: "Cancel", value: null },
  ]);
  if (v) await run({ c: "declare_raid", team: p.team });
}

/** Why an item cannot be in the deal, under its name. */
function whyLine(why) {
  return why ? h("div.trade-why", `${why[0].toUpperCase()}${why.slice(1)}${/[.!?…"”]$/.test(why) ? "" : "."}`) : null;
}

/** Cancels a standing deal (`cancel_deal`), after asking. */
async function cancelDeal(text, deal) {
  const v = await ask("Cancel deal?", `${text}. Cancelling ends every item of the deal now.`, [
    { label: "Cancel deal", value: true, primary: true },
    { label: "Keep", value: null },
  ]);
  if (v) await run({ c: "cancel_deal", deal });
}

/** The trade screen with player `with`: both trade tables; clicking an item puts it into the
 *  deal (an item that goes on both sides, such as a peace treaty, goes on both, and is greyed on
 *  both when either side refuses it), gold as an amount; Propose offers it. */
export async function openTrade(withPlayer, name = null, { opening = null } = {}) {
  const m = openModal({ title: `Trade with ${name ?? S.players.get(withPlayer)?.name ?? `player ${withPlayer}`}`, body: [h("p.dim", "…")], tag: "trade", wide: true, buttons: [{ label: "Close", value: null }] });
  let t;
  try {
    t = await api.query("trade", { with: withPlayer });
  } catch (e) {
    m.setBody(h("p.warn", errorText(e)));
    return m.done;
  }
  // The leader greets you, or refuses to talk (Civ4 opens the screen on its line).
  const leader = t.contact || /refuses to talk/.test(t.why_not ?? "") ? leaderHead(withPlayer, opening) : null;
  if (leader && !opening) speech(withPlayer).then((r) => !m.closed && leader.say(r?.text));
  if (!t.contact) {
    const pl = S.players.get(withPlayer);
    m.setBody(leader?.el, h("p.warn", leader && pl ? `${pl.name} refuses to talk.` : (t.why_not ?? "No contact.")));
    return m.done;
  }
  // The deal: per side, the chosen items by key (gold: the amount typed); `troops`, a loan of
  // troops (crusades, docs/CRUSADE.md: `{lend, target, mission, duration, strength,
  // units}`, lent by you when `lend`), at most one.
  const deal = { give: new Map(), get: new Map(), troops: null };
  const keyOf = (it) => `${it.item}:${it.data}`;
  const isDual = (it) => DUAL_ITEMS.includes(tname("TradeableItem", it.item));
  const isGold = (it) => ["TRADE_GOLD", "TRADE_GOLD_PER_TURN"].includes(tname("TradeableItem", it.item));
  const status = h("p.dim");
  // Values (the trade query's `value`: the points the leader puts on an item, + for what it gets,
  // - for what it gives; gold and gold per turn per piece; null for no value) and the summary of
  // the deal, with the answer the leader would give (the `trade_answer` query).
  const hasValue = (it) => it.value !== null && it.value !== undefined;
  const points = (it, amount) => (!hasValue(it) ? 0 : isGold(it) ? it.value * amount : it.value);
  const signed = (n) => (n > 0 ? `+${n}` : n < 0 ? `−${-n}` : "0");
  const valueText = (it, sel) => (!hasValue(it) ? (it.refusal ? "refused" : isDual(it) ? "swap" : "no value") : isGold(it) && !sel ? `${signed(it.value)} each` : signed(points(it, sel?.data ?? 1)));
  const valueTip = (it) => {
    if (!hasValue(it)) return it.refusal ? `Refused: ${it.refusal}.` : isDual(it) ? "No value. Traded only for the same item." : "No value. Adds 0 to the deal.";
    // The leader's own breakdown of the value (the trade query's `value_note`).
    if (it.value_note) return it.value_note;
    const v = Math.abs(it.value);
    const turns = it.value_turns;
    switch (tname("TradeableItem", it.item)) {
      case "TRADE_GOLD":
        return `${v} per gold.`;
      case "TRADE_GOLD_PER_TURN":
        return `${v} per gold per turn: ${v / turns} per gold × ${turns} turns. Lease: ${turns} turns at least, then either side may cancel it.`;
      case "TRADE_RESOURCES":
        return `${v}: ${v / turns} per turn × ${turns} turns. Lease: ${turns} turns at least, then either side may cancel it.`;
      case "TRADE_PEACE_TREATY":
        return "Value of ending the war for the receiving side.";
      case "TRADE_WAR":
        return "Price of declaring war.";
    }
    return null;
  };
  const summary = h("div.trade-summary", { hidden: true });
  // The value shown for the gold they give: the answer replaces its per-gold value with the value
  // of the amount asked (the leader's price of its gold rises with the amount).
  let theirGold = null;
  // A gift's lines: what they recorded of your gifts, this gift, the relations after it, the tiers
  // (the engine's `steps`, `[threshold, relations]` increasing: the highest at or under the total
  // gives the relations).
  const giftLines = (tr, offered) => {
    const g = tr.gifts;
    const steps = g.steps ?? [];
    const after = steps.reduce((rel, [at, n]) => (g.value + offered >= at ? n : rel), 0);
    const tiers = steps.length ? [`<${steps[0][0]}: no effect`] : [];
    steps.forEach(([at, n], i) => tiers.push(i + 1 < steps.length ? `${at}-${steps[i + 1][0]}: +${n} relations` : `${at} or more: +${n} relations`));
    return [
      h("div", `Current value of gifts: ${g.value}.`),
      h("div", `Value of this gift: ${offered}.`),
      h("div", after > 0 ? `Effect: +${after} relations for ${tr.turns} turns${after !== g.relations ? ` (now +${g.relations})` : ""}.` : "Effect: none."),
      h("div.dim", `Gift tiers: ${tiers.join(". ")}. Gifts count for ${tr.turns} turns.`),
    ];
  };
  let asked = 0;
  const refreshSummary = async () => {
    const give = [...deal.give.values()];
    const get = [...deal.get.values()];
    if (!give.length && !get.length && !deal.troops) {
      summary.hidden = true;
      return;
    }
    let offered = 0;
    let requested = 0;
    for (const it of t.we_give) if (deal.give.has(keyOf(it))) offered += points(it, deal.give.get(keyOf(it)).data);
    for (const it of t.they_give) if (deal.get.has(keyOf(it))) requested -= points(it, deal.get.get(keyOf(it)).data);
    // Only your side: a gift; only theirs: a demand (the trade query's `tribute`); else a trade.
    const mode = deal.troops ? "trade" : !get.length ? "gift" : !give.length ? "demand" : "trade";
    const tr = t.tribute;
    const linesOf = (requested) =>
      mode === "gift"
        ? giftLines(tr, offered)
        : mode === "demand"
          ? [h("div", `This would ask for: ${requested}.`)]
          : [h("div", `Total offered: ${offered}`), h("div", `Total requested: ${requested}`)];
    let lines = linesOf(requested);
    summary.dataset.mode = mode;
    summary.replaceChildren(...lines);
    summary.hidden = false;
    // A loan of troops is judged on its own terms (`propose_loan`): no answer in advance.
    if (deal.troops) return;
    const ask = ++asked;
    let r;
    try {
      r = await api.query("trade_answer", { with: withPlayer, give, get });
    } catch {
      return;
    }
    if (ask !== asked || m.closed || r.accept === null || r.accept === undefined) return;
    // The gold asked of them, at its value for the amount (the answer's `gold`).
    const goldIt = t.they_give.find((it) => tname("TradeableItem", it.item) === "TRADE_GOLD" && deal.get.has(keyOf(it)));
    if (r.gold && goldIt) {
      const v = r.gold.value;
      requested += points(goldIt, deal.get.get(keyOf(goldIt)).data) - (v ?? 0);
      lines = linesOf(requested);
      if (theirGold) {
        theirGold.textContent = v === null || v === undefined ? "refused" : signed(v);
        tip(theirGold, r.gold.note ?? (v === null || v === undefined ? "Refused." : null));
      }
    }
    const answer = h("div", { "data-answer": r.accept ? "accepted" : "refused" }, "This proposal will be ", h(r.accept ? "b.good" : "b.warn", r.accept ? "accepted" : "refused"), ".");
    const reason = r.why ? h("div.dim", `Reason: ${r.why}.`) : null;
    if (mode === "gift") summary.replaceChildren(...[...lines, answer, r.accept ? null : reason].filter(Boolean));
    else if (mode === "demand" && requested === 0 && r.accept) {
      // A request that costs them nothing is no demand: nothing is recorded, nothing changes.
      summary.replaceChildren(...[...lines, answer, reason].filter(Boolean));
    } else if (mode === "demand") {
      // The most they would hand over is what is asked plus the answer's margin.
      const most = Math.max(0, requested + (r.margin ?? -requested));
      const effect = `Effect: −1 relations for ${tr.turns} turns. No further demands for ${tr.demands.pause_turns} turns.`;
      summary.replaceChildren(...[h("div", `Maximum possible value extorted: ${most}.`), ...lines, answer, r.accept ? h("div", effect) : reason].filter(Boolean));
    } else summary.replaceChildren(...[...lines, answer, reason].filter(Boolean));
  };
  const draw = () => {
    const side = (list, mapKey, other, title, none = "Nothing.") =>
      h(
        "div.trade-side",
        h("h4", title),
        list.length
          ? list.map((it) => {
              const k = keyOf(it);
              const on = deal[mapKey].has(k);
              // Refused by its side, or (an item on both sides) by the other side.
              const refusal = tradeRefusal(it, other);
              const denied = !!refusal || !!it.refusal;
              const why = it.refusal ? it.refusal : refusal ? `${refusal.twin ? "the other side refuses: " : ""}${dname("DenialType", refusal.denial)}` : "";
              const label = isGold(it) ? `${tradeItemLabel({ ...it, data: 0 })} (up to ${it.max})` : tradeItemLabel(it);
              const value = h("span.trade-value", { class: !hasValue(it) || it.value === 0 ? "none" : it.value > 0 ? "plus" : "minus", tip: valueTip(it) }, valueText(it, deal[mapKey].get(k)));
              if (mapKey === "get" && tname("TradeableItem", it.item) === "TRADE_GOLD") theirGold = value;
              const row = h(
                "div.trade-item",
                { class: on ? "on" : "", "data-item": tname("TradeableItem", it.item), "data-data": it.data, tip: itemTip(it) },
                h(
                  "button.small",
                  {
                    disabled: denied || (isGold(it) && !it.max),
                    title: denied ? `Refused (${why})` : "Add to the deal / take it out",
                    onclick: () => {
                      const toggle = (map, item) => (map.has(keyOf(item)) ? map.delete(keyOf(item)) : map.set(keyOf(item), { item: item.item, data: isGold(item) ? Math.min(item.max, 1) : item.data }));
                      toggle(deal[mapKey], it);
                      if (isDual(it)) {
                        const twin = other.find((o) => o.item === it.item);
                        const otherKey = mapKey === "give" ? "get" : "give";
                        if (twin && deal[mapKey].has(k) !== deal[otherKey].has(keyOf(twin))) toggle(deal[otherKey], twin);
                      }
                      draw();
                    },
                  },
                  on ? "✓" : "+",
                ),
                offerIcon(it),
                h("span.trade-label", label, it.value_turns ? h("span.dim", " (lease)") : null, denied ? whyLine(why) : null),
                on && isGold(it)
                  ? h("input.amount", {
                      type: "number",
                      min: 1,
                      max: it.max,
                      value: deal[mapKey].get(k).data,
                      oninput: (ev) => {
                        const sel = deal[mapKey].get(k);
                        sel.data = Math.max(1, Math.min(it.max, Number(ev.target.value) || 1));
                        value.textContent = valueText(it, sel);
                        refreshSummary();
                      },
                    })
                  : null,
                value,
              );
              return row;
            })
          : h("p.dim.trade-none", none),
        troopsRow(mapKey),
      );
    // Troops (crusades): a loan of units, each way; adding it opens the troops screen
    // (the enemy, the mission, the turns, the units you send), the rest of the deal its price.
    const troopsRow = (mapKey) => {
      const lend = mapKey === "give";
      const way = lend ? t.troops?.lend : t.troops?.borrow;
      if (!way || t.war) return null;
      const on = !!deal.troops && deal.troops.lend === lend;
      const denied = !way.targets.length;
      const edit = async () => {
        const terms = await openTroops({ lend, other: withPlayer, way, mine: t.troops.lend.units, maxTurns: t.troops.max_turns, current: on ? deal.troops : null });
        if (terms && !m.closed) {
          deal.troops = terms;
          draw();
        }
      };
      return h(
        "div.trade-item.troops",
        { class: on ? "on" : "", "data-item": "TROOPS", "data-side": mapKey },
        h(
          "button.small",
          {
            disabled: denied,
            title: denied ? `Not now (${way.why_not})` : on ? "Take the troops out of the deal" : "Add troops to the deal…",
            onclick: () => {
              if (on) {
                deal.troops = null;
                draw();
              } else edit();
            },
          },
          on ? "✓" : "+",
        ),
        hd2dSkin() ? isoIcon("attack", { px: 18 }) : null,
        h("span.trade-label", on ? troopsLabel(deal.troops, t.troops?.lend.units) : lend ? "Troops: lend your units…" : "Troops: borrow theirs…", denied ? whyLine(way.why_not) : null),
        on ? h("button.link.small", { "data-troops-edit": mapKey, onclick: edit }, "change") : null,
      );
    };
    const atWar = h("p.warn", { title: "A deal makes peace, so it must hold the peace treaty (or a capitulation)." }, "You are at war.");
    // A raid war (docs/RAIDS.md, 13.14): its chip and state line; its peace is an ordinary treaty.
    const raid = t.raid_war ? h("p.warn.raid-war", { title: "A deal makes peace, so it must hold the peace treaty (or a capitulation)." }, keywordChips(t.raid_war.reminders), ` · ${t.raid_war.state}`) : null;
    m.setBody(
      leader.el,
      t.war ? (raid ?? atWar) : null,
      h("div.trade", side(t.we_give, "give", t.they_give, "You give"), side(t.they_give, "get", t.we_give, "They give")),
      summary,
      status,
    );
    refreshSummary();
  };
  m.setButtons([
    {
      label: "Propose",
      primary: true,
      onClick: async () => {
        const give = [...deal.give.values()];
        const get = [...deal.get.values()];
        const k = deal.troops;
        if (!give.length && !get.length && !k) {
          status.textContent = "Put something into the deal first.";
          return;
        }
        // With troops in it the deal is a loan, the other items its price (`propose_loan`).
        const reply = k
          ? await run({ c: "propose_loan", to: withPlayer, lend: k.lend, target: k.target, mission: k.mission, strength: k.strength, duration: k.duration, give, get, units: k.units })
          : await run({ c: "propose_deal", to: withPlayer, give, get });
        if (!reply) return;
        // The leader answers (Civ4's lines for a deal: peace, a gift, a demand, a trade).
        const accepted = !!reply.r?.accepted;
        const weGet = get.length || (k && !k.lend);
        const weGive = give.length || (k && k.lend);
        const peace = t.war;
        const comment = accepted ? (peace ? "AI_DIPLOCOMMENT_PEACE" : weGet ? "AI_DIPLOCOMMENT_ACCEPT" : "AI_DIPLOCOMMENT_THANKS") : peace ? "AI_DIPLOCOMMENT_NO_PEACE" : weGive ? "AI_DIPLOCOMMENT_NO_DEAL" : "AI_DIPLOCOMMENT_REJECT";
        if (accepted) {
          // The tables change with the deal (gold spent, peace made): read them again.
          try {
            t = await api.query("trade", { with: withPlayer });
          } catch {
            /* keep the old tables */
          }
          deal.give.clear();
          deal.get.clear();
          deal.troops = null;
          draw();
          status.textContent = "Accepted.";
          status.className = "good";
        } else {
          status.textContent = "Refused.";
          status.className = "warn";
        }
        status.dataset.answer = accepted ? "accepted" : "declined";
        const r = await speech(withPlayer, comment);
        if (!m.closed) leader.say(r?.text);
      },
    },
    { label: "Close", value: null },
  ]);
  draw();
  return m.done;
}
