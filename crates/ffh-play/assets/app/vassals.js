// Vassals (docs/VASSALS.md, sections 4 and 6):
// - `openVassals`: the Vassals screen (F8): bloc summary, bloc-wide quick switches, per-vassal
//   cards (mandate, military readiness & economic weight, conquest/raid offense toggles, map
//   waypoint, commerce tribute, flowing spare resources/mana, city transfer).
// - `openFormVassal`: forming a Dominion of your own cities (reached from Cities F1 and Vassals F8).
// The client does no arithmetic and writes no rules text of its own beyond the server's readouts.

import * as api from "./api.js";
import { S, dname } from "./state.js";
import { h, errorText } from "./dom.js";
import { openModal, ask } from "./modals.js";
import { run } from "./commands.js";
import { withCalc } from "./calc.js";
import { leaderPortrait, PORTRAIT } from "./portraits.js";
import { addHelp } from "./help.js";

addHelp({
  id: "vassals",
  group: "Empire",
  title: "Vassals",
  body: () => [
    h("p", "Vassals are permanent AI subjects with no path to victory. Other civilizations treat you and your vassals as one diplomatic bloc: war, peace, raid wars, and open borders are negotiated through you alone."),
    h(
      "ul",
      h("li", "Dominion: a civilization you founded from your own or captured cities. You share one technology tree, and its research is added to yours. Its gold is its own."),
      h("li", "Tributary: a civilization that capitulated or became your vassal. It keeps its own technologies and research, and pays 10% of its commerce."),
    ),
    h("h4", "Mandates"),
    h(
      "ul",
      h("li", "Economy: trims excess field soldiers to garrisons and focuses on economy."),
      h("li", "Steady: maintains a normal peacetime standing force."),
      h("li", "Mobilize: builds up a wartime field force even during peace and stops peacetime disbanding. A Tributary pays no tribute."),
    ),
    h("h4", "War, raids, and waypoints"),
    h(
      "ul",
      h("li", "Conquest wars: choose whether each vassal campaigns offensively or holds home territory."),
      h("li", "Raid wars: vassals hold home by default and never escalate a raid war on their own. The 2-squad raid limit is shared across your bloc."),
      h("li", "Waypoints: assign an enemy city to assault or raid, a bloc city to defend, or one of your land groups to support."),
    ),
    h("h4", "Resources and mana"),
    h(
      "ul",
      h("li", "Spare resources and spare map-node mana flow automatically from your vassals to you."),
      h("li", "Palace mana is never traded and never flows from vassals."),
    ),
  ],
});

const MANDATES = [
  { id: 0, label: "Economy", tribute: "10%", tip: "Trim excess field soldiers to garrisons and focus on economy." },
  { id: 1, label: "Steady", tribute: "10%", tip: "Maintain a peacetime standing force." },
  { id: 2, label: "Mobilize", tribute: "0%", tip: "Build up a wartime field force even at peace." },
];

/** A mandate button's label and tip; its tribute is a Tributary's alone. */
const mandateLabel = (md, tributary) => (tributary ? `${md.label} (${md.tribute})` : md.label);
const mandateTip = (md, tributary) => (tributary ? `${md.tip} Tribute: ${md.tribute} of commerce.` : md.tip);

/** Builds the `<select>` options for assigning a vassal waypoint. */
function waypointSelect(targets, current, onPick) {
  const curKey = current?.kind && current.kind !== "none" ? `${current.kind}:${current.target}` : "none:";
  const opt = (value, label) => h("option", { value, selected: value === curKey }, label);
  const groups = [opt("none:", "Home defense")];
  if (targets.assault?.length) {
    groups.push(h("optgroup", { label: "Assault city" }, targets.assault.map((c) => opt(`assault:${c.id}`, `Assault ${c.name} (${c.owner_name})`))));
  }
  if (targets.defend?.length) {
    groups.push(h("optgroup", { label: "Defend city" }, targets.defend.map((c) => opt(`defend:${c.id}`, `Defend ${c.name} (${c.owner_name})`))));
  }
  if (targets.support?.length) {
    groups.push(h("optgroup", { label: "Support group" }, targets.support.map((a) => opt(`support:${a.id}`, `Support ${a.name} (${a.units})`))));
  }
  if (targets.raid?.length) {
    groups.push(h("optgroup", { label: "Raid city" }, targets.raid.map((c) => opt(`raid:${c.id}`, `Raid ${c.name} (${c.owner_name})`))));
  }
  return h(
    "select.vassal-wp-select",
    {
      onchange: (e) => {
        const [kind, raw] = String(e.target.value).split(":");
        const target = kind === "none" ? null : Number(raw);
        onPick(kind, target);
      },
    },
    groups,
  );
}

/** Renders bonus chips for flowing spare resources and spare map-node mana. */
function resourceChips(list, emptyText = "None") {
  if (!list?.length) return h("span.dim", emptyText);
  return h(
    "span.vassal-bonuses",
    list.map((b) => h(`span.vassal-bonus${b.mana ? ".mana" : ""}`, b.count > 1 ? `${b.name} ×${b.count}` : b.name)),
  );
}

/** The Vassals screen (F8); resolves when it closes. */
export async function openVassals({ centerOn } = {}) {
  const m = openModal({
    title: "Vassals",
    help: "vassals",
    body: [h("p.dim", "…")],
    tag: "vassals",
    wide: true,
    buttons: [{ label: "Close", value: null }],
  });

  const load = async () => {
    let r;
    try {
      r = await api.query("vassals");
    } catch (e) {
      return m.setBody(h("p.warn", errorText(e)));
    }
    if (m.closed) return;

    const act = async (cmd) => {
      if (await run(cmd)) await load();
    };

    const s = r.summary;
    const buttons = [];
    if (r.can_form) {
      buttons.push({ label: "Form a Dominion…", onClick: () => openFormVassal().then(() => !m.closed && load()) });
    }
    buttons.push({ label: "Close", value: null });
    m.setButtons(buttons);

    if (!r.vassals.length) {
      m.setBody(
        h("p", "You have no vassals."),
        h("p.dim", "Form a Dominion from 3 or more of your cities or from a captured city. A rival that capitulates becomes a Tributary."),
      );
      return;
    }

    const readinessCounts = [
      s.ready ? `${s.ready} Ready` : null,
      s.unready ? `${s.unready} Unready` : null,
      s.overweight ? `${s.overweight} Overweight` : null,
    ]
      .filter(Boolean)
      .join(", ");

    const tributaries = s.count - s.dominions;
    const kinds = [
      s.dominions ? `${s.dominions} Dominion${s.dominions === 1 ? "" : "s"}` : null,
      tributaries ? `${tributaries} Tributar${tributaries === 1 ? "y" : "ies"}` : null,
    ].filter(Boolean).join(", ");
    const researchNode = s.dominions ? h("span.vassal-tribute-total", `Dominion research: +${s.dominion_research} per turn`) : null;
    const tributeNode = tributaries ? withCalc(
      h(
        "span.vassal-tribute-total",
        `Tribute: +${s.tribute_commerce_text} commerce per turn`,
        s.tribute_commerce_x100 > 0 ? h("span.dim", ` (+${s.tribute_research_text} research, +${s.tribute_gold_text} gold)`) : null,
      ),
      s.tribute_calc,
    ) : null;

    const summary = h(
      "div.vassals-summary",
      h(
        "div.vassals-summary-stats",
        h("span", h("b", kinds), ` · ${s.total_field_soldiers} field soldiers`, readinessCounts ? ` (${readinessCounts})` : ""),
        researchNode,
        tributeNode,
      ),
      h("div.vassals-summary-bonuses", h("span.dim", "Auto-flowing resources & mana: "), resourceChips(s.resources_received, "No spare resources flowing")),
      h(
        "div.vassals-bulk",
        h("span.dim", "All vassals:"),
        ...MANDATES.map((md) =>
          h(
            "button.small",
            {
              "data-bulk-mandate": md.id,
              title: `Set every vassal to ${md.label}`,
              onclick: () => act({ c: "vassal_mandate", mandate: md.id }),
            },
            mandateLabel(md, tributaries > 0),
          ),
        ),
        h("span.dim.bulk-sep", "Waypoint:"),
        waypointSelect(r.waypoint_targets, null, (kind, target) => act({ c: "vassal_waypoint", kind, target })),
      ),
    );

    const cards = r.vassals.map((v) => {
      const mil = v.military;
      const badge = withCalc(
        h(`span.vassal-badge.readiness-${mil.readiness}`, `${mil.readiness_label} · ${mil.field_soldiers}/${mil.target_soldiers}`),
        mil.calc,
      );
      const mandateBtns = MANDATES.map((md) =>
        h(
          `button.small.mandate-btn${v.mandate === md.id ? ".active" : ""}`,
          {
            "data-vassal-mandate": `${v.id}:${md.id}`,
            "aria-pressed": String(v.mandate === md.id),
            title: mandateTip(md, !v.dominion),
            onclick: () => act({ c: "vassal_mandate", vassal: v.id, mandate: md.id }),
          },
          mandateLabel(md, !v.dominion),
        ),
      );
      const wpShow =
        v.waypoint.kind !== "none" && v.waypoint.x !== null && v.waypoint.y !== null && centerOn
          ? h(
              "button.small",
              {
                title: "Center map on waypoint",
                onclick: () => {
                  centerOn(v.waypoint.x, v.waypoint.y);
                  m.close(null);
                },
              },
              "Show",
            )
          : null;
      const wpClear =
        v.waypoint.kind !== "none"
          ? h("button.small", { title: "Return to home defense", onclick: () => act({ c: "vassal_waypoint", vassal: v.id, kind: "none", target: null }) }, "Clear")
          : null;

      const transferControl = r.transferable_cities.length
        ? h(
            "select.vassal-transfer-select",
            {
              "data-transfer-vassal": v.id,
              onchange: async (e) => {
                const cid = Number(e.target.value);
                e.target.value = "";
                if (!cid && cid !== 0) return;
                const city = r.transferable_cities.find((c) => c.id === cid);
                if (!city) return;
                const yes = await ask("Give city to vassal", `Give ${city.name} (size ${city.size}) intact to ${v.name}? Your units in the city stay yours.`, [
                  { label: "Give city", value: true, primary: true, careful: true },
                  { label: "Cancel", value: null },
                ]);
                if (yes) await act({ c: "vassal_transfer_city", vassal: v.id, city: cid });
              },
            },
            h("option", { value: "" }, "Give city…"),
            ...r.transferable_cities.map((c) => h("option", { value: c.id }, `${c.name} (size ${c.size})`)),
          )
        : null;

      return h(
        "div.vassal-card",
        { "data-vassal": v.id },
        h(
          "div.vassal-card-head",
          h(
            "div.vassal-identity",
            leaderPortrait(v.leader, { size: PORTRAIT.medium }),
            h(
              "div",
              h("div.vassal-title", h("b", v.name), h("span.dim", ` · ${v.kind} · ${dname("CivilizationType", v.civ)} · ${v.cities} cit${v.cities === 1 ? "y" : "ies"}`)),
              h("div.vassal-status-line", mil.status_line),
              v.research ? h("div.dim.small", `Researching: ${v.research}`) : null,
            ),
          ),
          badge,
        ),
        h(
          "div.vassal-controls",
          h("div.vassal-control-row", h("span.vassal-label", "Mandate"), h("div.vassal-seg", mandateBtns)),
          h(
            "div.vassal-control-row",
            h("span.vassal-label", "Orders"),
            h(
              "button.small.offense-btn",
              {
                class: v.war_offense ? "active" : "",
                "data-vassal-war": v.id,
                "aria-pressed": String(!!v.war_offense),
                title: "Toggle whether this vassal fights offensively in wars of conquest",
                onclick: () => act({ c: "vassal_offense", vassal: v.id, war: !v.war_offense }),
              },
              v.war_offense ? "Conquest: Fight" : "Conquest: Hold home",
            ),
            h(
              "button.small.offense-btn",
              {
                class: v.raid_offense ? "active" : "",
                "data-vassal-raid": v.id,
                "aria-pressed": String(!!v.raid_offense),
                title: "Toggle whether this vassal sends raiders during raid wars (never exceeds the bloc's 2-squad limit)",
                onclick: () => act({ c: "vassal_offense", vassal: v.id, raid: !v.raid_offense }),
              },
              v.raid_offense ? "Raids: Active" : "Raids: Hold home",
            ),
          ),
          h(
            "div.vassal-control-row",
            h("span.vassal-label", "Waypoint"),
            waypointSelect(r.waypoint_targets, v.waypoint, (kind, target) => act({ c: "vassal_waypoint", vassal: v.id, kind, target })),
            wpShow,
            wpClear,
          ),
        ),
        h(
          "div.vassal-foot",
          v.dominion ? withCalc(
            h("span.vassal-tribute", `Research: +${v.dominion_research} per turn`),
            v.dominion_research_calc,
          ) : withCalc(
            h("span.vassal-tribute", v.tribute_percent > 0 ? `Tribute: +${v.tribute_text} commerce per turn (${v.tribute_percent}%)` : "Tribute: 0 (Mobilize)"),
            v.tribute_calc,
          ),
          h("div.vassal-sent", h("span.dim", "Flowing: "), resourceChips(v.resources_sent, "none")),
          transferControl,
        ),
      );
    });

    m.setBody(summary, h("div.vassal-cards", cards));
  };

  load();
  return m.done;
}

/** The Form a Dominion picker; resolves when it closes. */
export async function openFormVassal() {
  const chosen = new Set();
  const m = openModal({ title: "Form a Dominion", body: [h("p.dim", "…")], tag: "form-vassal", buttons: [{ label: "Close", value: null }] });
  const load = async () => {
    let r;
    try {
      r = await api.query("form_vassal", { cities: [...chosen] });
    } catch (e) {
      return m.setBody(h("p.warn", errorText(e)));
    }
    if (m.closed) return;
    const rows = r.cities.map((c) =>
      h(
        "label.vassal-city",
        { title: c.disabled ?? "", "data-city": c.id },
        h("input", {
          type: "checkbox",
          checked: c.chosen,
          disabled: !!c.disabled,
          onchange: (e) => {
            if (e.target.checked) chosen.add(c.id);
            else chosen.delete(c.id);
            load();
          },
        }),
        ` ${c.capital ? "★ " : ""}${c.name}`,
        c.disabled ? h("span.dim", ` · ${c.disabled}`) : null,
      ),
    );
    m.setBody(
      h("div.vassal-cities", rows),
      h("p.vassal-chosen", r.chosen_line),
      r.ruler ? h("p.vassal-ruler", r.ruler) : null,
      h("p.vassal-effect", r.effect),
      r.refusal ? h("p.warn.vassal-refusal", r.refusal) : null,
    );
    m.setButtons([
      { label: r.button, primary: true, disabled: !!r.refusal, onClick: () => confirmForm(r, [...chosen], m) },
      { label: "Close", value: null },
    ]);
  };
  load();
  return m.done;
}

/** Asks before forming (it cannot be undone), then forms the Dominion and closes the picker. */
async function confirmForm(r, cities, m) {
  const yes = await ask("Form a Dominion", r.confirm, [
    { label: r.button, value: true, primary: true, careful: true },
    { label: "Cancel", value: null },
  ], { tag: "form-vassal-confirm" });
  if (!yes) return;
  await run({ c: "form_vassal", cities });
  m.close(true);
}
