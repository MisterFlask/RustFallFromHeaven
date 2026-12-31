// A squad order can affect every eligible soldier. A promotion always uses the
// command from one soldier's own query, independent of the map's order selection.
import * as api from "./api.js";
import { S, dname, info, unitLabel, me, observing, on, ownUnitsAt, tname } from "./state.js";
import { h, errorText, toast } from "./dom.js";
import { openModal } from "./modals.js";
import { run } from "./commands.js";
import { squadLine } from "./engagements.js";
import { effectsOf } from "./infotips.js";
import { keywordChips } from "./keywords.js";
import { render as markup } from "./markup.js";
import { unitFigure, isoPromotionIcon } from "./isoui.js";

const ADVICE = {
  archetype: "Each level above 1 adds the listed stats, including levels already earned. If an upgrade cannot use this archetype, choose a new one.",
  specialty: "Choose one permanent damage bonus. Your archetype continues to improve with every level.",
  "card ability": "Learn one ability from your cards. It leaves your two training choices and level unchanged.",
  "primary sphere": "Choose a permanent sphere from your available mana. Its passive belongs to this wizard. Both spheres advance with Channeling.",
  "secondary sphere": "Choose a second permanent sphere. It grants spells through your Channeling rank. Only the primary grants a passive.",
};

export function readyToPromote(u) {
  return !!u?.promo_ready && u.owner === me()?.player && S.status?.phase === "human" && !observing();
}

// A portrait can be outside the map selection. Follow its actual squad. For a
// force without a permanent formation, follow its command or movement group.
export function promotionPeers(unit, tile) {
  const same = (u) => {
    if (unit.squad?.id != null && !unit.squad.dealt) return u.squad?.id === unit.squad.id;
    if (u.squad?.hero != null) return false;
    if (unit.army != null) return u.army === unit.army;
    if (unit.garrison != null) return u.garrison === unit.garrison;
    return unit.group != null && u.group === unit.group;
  };
  return tile.filter((u) => u.owner === unit.owner && (u.id === unit.id || same(u))).map((u) => u.id);
}

export function promotionOffers(actions, id) {
  return actions.filter(({ kind, enabled, cmd, promotion }) => kind === "promotion" && enabled && cmd?.c === "do_command" &&
    !cmd.alt && cmd.units?.length === 1 && cmd.units[0] === id && cmd.data1 === promotion &&
    tname("CommandType", cmd.command) === "COMMAND_PROMOTION");
}

function promotionName(u) {
  return unitLabel(u);
}

function standing(u) {
  return `Level ${u.level} · ${squadLine(u) ?? `Unit #${u.id}`}`;
}

function identity(u) {
  return `${promotionName(u)} · ${standing(u)}`;
}

/** What a choice does. Its first line, the kind of training ("Primary archetype"), is the heading's;
 *  a number stays on the line of its stat. */
export function choiceEffects(text, stage) {
  const own = stage ? text.replace(/^(Primary archetype|Role|Primary sphere|Secondary sphere|Secondary specialty|Chaos II mutation)\s*(\[NEWLINE\]|\n)\s*/, "") : text;
  return own.replace(/([+-]\d+%?) (?=[A-Z]{2})/g, "$1\u00a0");
}

// The badge is a sibling of the portrait or drag target. Its key and pointer
// events must never select, drag or exchange members of the formation.
export function promotionBadge(u, changed) {
  if (!readyToPromote(u)) return null;
  const label = `Promote ${identity(u)}`;
  return h("button.promotion-badge", {
    type: "button", "data-promote-unit": u.id, "aria-label": label, title: label,
    onkeydown: (e) => { if (["Enter", " ", "Tab"].includes(e.key)) e.stopPropagation(); },
    onclick: (e) => {
      e.stopPropagation();
      promoteUnit(u, changed);
    },
  }, h("span", { "aria-hidden": "true" }, "↑"));
}

export function promoteUnit(u, changed) {
  return openPromotions(promotionPeers(u, ownUnitsAt(u.x, u.y)), u.id, changed);
}

// api.cmd and the refreshed view can arrive in either order. Use the new view
// for the badges and the next pick (the same unit may have earned another).
export function afterRefresh(version, done) {
  if (S.view?.view_version >= version) return done();
  const off = on("view", (view) => {
    if (view.view_version < version) return;
    off();
    done();
  });
}

/** The squad button starts with a roster. A badge goes straight to that member.
 *  Only the list of ids is kept across picks. Recheck eligibility at each step. */
export function openPromotions(ids, target = null, changed = null) {
  const ready = () => ids.map((id) => S.units.get(id)).filter(readyToPromote);
  const initial = ready();
  if (!initial.length || (target != null && !initial.some((u) => u.id === target))) return;
  const m = openModal({
    title: "Promotions", tag: "promotions", className: "promotion-menu",
    buttons: [{ label: "Close", value: null }],
  });
  let request = 0;
  let saving = false;
  const show = (...nodes) => {
    m.setBody(...nodes);
    m.el.querySelector(".modal-body").scrollTop = 0;
    // Never leave focus on a permanent choice after replacing the contents.
    m.el.querySelector(".modal-buttons button")?.focus({ preventScroll: true });
  };

  function roster(message = null, previous = null) {
    const members = ready();
    const last = S.units.get(previous);
    const peers = last && promotionPeers(last, members);
    const next = members.find((u) => u.id !== previous && peers?.includes(u.id));
    if (!members.length) {
      if (message) toast(message);
      m.close(message ? "promoted" : null);
      return;
    }
    show(
      message && h("p.promotion-result", { role: "status" }, message),
      h("div.promotion-heading", h("h3", `Ready to promote (${members.length})`),
        previous != null && next ? h("button.primary", { onclick: () => choose(next.id) }, "Next eligible") : null),
      h("div.options", members.map((u) =>
        h("button.option.promotion-member", { "data-promote-unit": u.id, onclick: () => choose(u.id) },
          h("span.promotion-fig", unitFigure(u.type, u.owner, 36, 36, u.look)),
          h("span", h("b", promotionName(u)), h("small", standing(u)), u.id === previous ? h("small", "Another choice available") : null)))),
    );
  }

  async function apply(unit, action, ticket, version) {
    if (saving || m.closed || ticket !== request) return;
    const id = unit.id;
    if (version !== S.view?.view_version || !readyToPromote(S.units.get(id))) return choose(id);
    saving = true;
    show(h("p", { role: "status" }, `Promoting ${identity(unit)}…`));
    const result = await run(action.cmd);
    if (!result?.r?.applied) {
      saving = false;
      return choose(id);
    }
    const message = `${identity(unit)} learned ${dname("PromotionType", action.promotion)}.`;
    afterRefresh(result.status.view_version, () => {
      saving = false;
      changed?.();
      if (!m.closed) roster(message, id);
    });
  }

  async function choose(id) {
    if (saving || m.closed) return;
    const ticket = ++request;
    const unit = S.units.get(id);
    if (!readyToPromote(unit)) return roster();
    const version = S.view.view_version;
    const heading = h("div.promotion-heading", unitFigure(unit.type, unit.owner, 42, 42, unit.look),
      h("div", h("h3", promotionName(unit)), h("div.dim", standing(unit))),
      ready().length > 1 ? h("button.small", { onclick: () => { ++request; roster(); } }, `Ready (${ready().length})`) : null);
    show(heading, h("p.dim", "Loading choices…"));
    try {
      const reply = await api.query("group", { units: [id] });
      if (m.closed || request !== ticket) return;
      if (version !== S.view?.view_version) return choose(id);
      const list = promotionOffers(reply.actions ?? [], id);
      const stage = list[0]?.training;
      const choice = stage ? `Choose ${stage === "archetype" ? "an" : "a"} ${stage}` : "Choose a promotion";
      show(heading,
        list.length ? h("h4", choice) : h("p.dim", "No promotions available."),
        ADVICE[stage] ? h("p.dim", ADVICE[stage]) : null,
        h("div.options", list.map((a) => {
          const effects = choiceEffects(effectsOf("PromotionType", a.promotion), stage);
          return h("button.option", { "data-promotion": a.promotion, onclick: () => apply(unit, a, ticket, version) },
            stage === "archetype" ? unitFigure(unit.type, unit.owner, 72, 72, { ...unit.look, primary: a.promotion }) : null,
            h("span.promotion-title", isoPromotionIcon(tname("PromotionType", a.promotion), { px: 16 }), dname("PromotionType", a.promotion)),
            effects ? h("small", markup(effects)) : null,
            // (Its choice has no tooltip: a chip shows what a keyword such as Cleave does.)
            keywordChips(info("PromotionType", a.promotion)?.reminders));
        })),
      );
    } catch (e) {
      if (!m.closed && ticket === request) show(heading, h("p.warn", errorText(e)), h("button", { onclick: () => choose(id) }, "Retry"));
    }
  }

  if (target != null || initial.length === 1) choose(target ?? initial[0].id);
  else roster();
  return m;
}
