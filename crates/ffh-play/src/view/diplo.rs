//! Trade (design §4.5 `propose_deal`, §4.6 `trade`): what the diplomacy screen offers, both ways,
//! and the checks a proposed deal must pass.
//!
//! The screen lists `CvPlayer::buildTradeTable` (ported here as [`trade_table`]: gold, gold per
//! turn, maps, vassal, open borders, defensive pact, permanent alliance, at war a peace treaty
//! and capitulation, then techs, resources, cities, and for an AI side peace, war and embargo
//! with third teams, civics and religions), each item greyed when `getTradeDenial` refuses it.
//! Gold and gold per turn are amounts up to the side's legal maximum (its gold; for gold per
//! turn `AI_maxGoldPerTurnTrade`'s human formula), for an AI side too: what an AI gives is its
//! accept or refuse (ffh-ai prices the gold it gives by what it costs it), never a limit of the
//! screen. The C++ AI's denials are not ported either
//! (ffh-core reads them as "no denial" except the rules-based ones); whether an AI accepts is its
//! controller's `consider_offer`. Each item carries the points the AI puts on it
//! (`Controller::trade_value`), and [`trade_answer`] tells what a deal would get before it is
//! proposed (`Controller::judge_offer`, which agrees with `consider_offer`).
//!
//! Whether an AI talks at all is [`ai_willing_to_talk`] (`CvPlayerAI::AI_isWillingToTalk`, which
//! gates the exe's diplomacy screen: "refuses to talk"): at war, not before its war counter
//! reaches its leader's refuse-to-talk threshold. A deal between teams at war always makes peace
//! (`CvDeal::addTrades` calls `makePeace` for any deal at war), so at war a deal must say so: a
//! peace treaty on both sides, or a capitulation, as the C++ AI's own war offers and counter
//! proposals have it (`AI_doDiplo`, `AI_counterPropose`). A gift alone would end the war past the
//! AI's peace judgement.

use ffh_core::deal::Deal;
use ffh_core::game::Game;
use ffh_core::ids::*;
use ffh_core::structs::TradeData;
use ffh_data::*;

use crate::json::Json;
use crate::query::{invalid, QueryErr};
use crate::view::Viewer;

fn item(item_type: TradeableItem, data: i32) -> TradeData {
    TradeData { item_type, data, offering: false, hidden: false }
}

/// C++ `CvPlayer::buildTradeTable(eOtherPlayer, ourList)`: the items `from` can give `to`.
pub fn trade_table(g: &Game, from: PlayerId, to: PlayerId) -> Vec<TradeData> {
    let d = g.d;
    let mut out = Vec::new();
    let mut add = |t: TradeData, check: bool| {
        if !check || g.player_can_trade_item(from, to, &t, false) {
            out.push(t);
        }
    };
    add(item(TradeableItem::TRADE_GOLD, 0), true);
    add(item(TradeableItem::TRADE_GOLD_PER_TURN, 0), true);
    add(item(TradeableItem::TRADE_MAPS, 0), true);
    add(item(TradeableItem::TRADE_VASSAL, 0), true);
    add(item(TradeableItem::TRADE_OPEN_BORDERS, 0), true);
    add(item(TradeableItem::TRADE_DEFENSIVE_PACT, 0), true);
    add(item(TradeableItem::TRADE_PERMANENT_ALLIANCE, 0), true);
    let (team, to_team) = (g.players[from].team, g.players[to].team);
    if g.at_war(team, to_team) {
        // "We are at war, allow a peace treaty option" (no canTradeItem check).
        add(item(TradeableItem::TRADE_PEACE_TREATY, 0), false);
        add(item(TradeableItem::TRADE_SURRENDER, 0), true);
    }
    for b in d.bonuses.keys() {
        add(item(TradeableItem::TRADE_RESOURCES, b.idx() as i32), true);
    }
    for &c in &g.players[from].cities {
        add(item(TradeableItem::TRADE_CITIES, c.0 as i32), true);
    }
    if !g.players[from].human {
        for kind in [TradeableItem::TRADE_PEACE, TradeableItem::TRADE_WAR, TradeableItem::TRADE_EMBARGO] {
            for t in g.civ_team_ids() {
                if g.team_is_alive(t) && t != team && t != to_team {
                    add(item(kind, t.0 as i32), true);
                }
            }
        }
    }
    for c in d.civics.keys() {
        add(item(TradeableItem::TRADE_CIVIC, c.idx() as i32), true);
    }
    for r in d.religions.keys() {
        add(item(TradeableItem::TRADE_RELIGION, r.idx() as i32), true);
    }
    out
}

/// The most gold `from` can give `to`: its gold (see the module docs).
pub fn max_gold(g: &Game, from: PlayerId, _to: PlayerId) -> i32 {
    g.players[from].gold.max(0)
}

/// The most gold per turn `from` can give (`AI_maxGoldPerTurnTrade`: for a human
/// `max(0, min(goldRate + gold / PEACE_TREATY_LENGTH, goldRate))`).
pub fn max_gold_per_turn(g: &Game, from: PlayerId, _to: PlayerId) -> i32 {
    let rate = g.player_calculate_gold_rate(from);
    let length = g.d.defines.peace_treaty_length.max(1);
    (rate + g.players[from].gold / length).min(rate).max(0)
}

/// The points the AI `judge` puts on `t` in a deal between `from` and `to` (`Controller::
/// trade_value`): positive for what it gets, negative for what it gives; gold and gold per turn
/// per piece. Null when it puts no price on the item (or `judge` is human).
fn value_json(g: &Game, judge: PlayerId, from: PlayerId, to: PlayerId, t: &TradeData) -> Json {
    let gets = judge == to;
    let item = if Deal::is_gold(t.item_type) { TradeData { data: 1, ..t.clone() } } else { t.clone() };
    let other = if gets { from } else { to };
    match g.controller(judge).trade_value(g, judge, other, &item, gets) {
        Some(v) => Json::from(if gets { v } else { -v }),
        None => Json::Null,
    }
}

fn item_json(g: &Game, judge: PlayerId, from: PlayerId, to: PlayerId, t: &TradeData) -> Json {
    let mut j = crate::jobj! {
        "item" => Json::idx(t.item_type),
        "data" => t.data,
        "denial" => Json::opt_idx(g.player_get_trade_denial(from, to, t)),
        "value" => value_json(g, judge, from, to, t),
    };
    // The judge's own words on the item: the rule by which it gives the item at no price
    // (`refusal`: the screen greys the item and shows the reason), and how its value is made up
    // (`value_note`: the value's tooltip).
    let c = g.controller(judge);
    if judge == from {
        if let Some(why) = c.trade_refusal(g, judge, to, t) {
            j.set("refusal", why);
        }
    }
    if let Some(note) = c.trade_note(g, judge, if judge == from { to } else { from }, t, judge == to) {
        j.set("value_note", note);
    }
    // A lease (an item that pays every turn while the deal lasts): the turns its value counts.
    if matches!(t.item_type, TradeableItem::TRADE_RESOURCES | TradeableItem::TRADE_GOLD_PER_TURN) {
        j.set("value_turns", g.d.defines.peace_treaty_length);
    }
    // The raid war (docs/RAIDS.md, 13.14): its peace is an ordinary treaty, named for it.
    if t.item_type == TradeableItem::TRADE_PEACE_TREATY && g.team_in_raid_war(g.players[from].team, g.players[to].team) {
        j.set("label", "Peace (ends the raid war)");
    }
    match t.item_type {
        TradeableItem::TRADE_GOLD => {
            j.set("max", max_gold(g, from, to));
        }
        TradeableItem::TRADE_GOLD_PER_TURN => {
            j.set("max", max_gold_per_turn(g, from, to));
        }
        // A capitulation that passes the capitulator to a puppet of its civilization
        // (docs/VASSALS.md, 5.4): its text, as the human reads it.
        TradeableItem::TRADE_SURRENDER => {
            let human = if judge == from { to } else { from };
            if let Some(text) = crate::view::vassals::capitulation_text(g, from, to, human) {
                j.set("label", text);
            }
        }
        // The diplomacy screen names the cities either side offers.
        TradeableItem::TRADE_CITIES if t.data >= 0 && g.cities.contains(CityId(t.data as u32)) => {
            j.set("name", crate::view::city_name(g, CityId(t.data as u32)));
        }
        _ => {}
    }
    j
}

/// C++ `CvPlayerAI::AI_isWillingToTalk(ePlayer)`: whether the AI `ai` talks to `other` (the exe
/// opens the diplomacy screen only then; the contact button's help says "refuses to talk"). At
/// war it refuses until its war counter reaches its leader's `iRefuseToTalkWarThreshold` (doubled
/// for a war it chose, shortened when the other side is clearly winning), and a vassal never
/// talks at war. In peace C++ also refuses while it remembers the other stopping trade with it
/// (`MEMORY_STOPPED_TRADING_RECENT`); that branch is not ported: when it was written the memory
/// never faded (the decay, C++ `CvPlayerAI::AI_doCounter`, was AI code ffh-ai did not run). The
/// decay is a rule now (`player_do_memory_decay`, 2026-11-18); the branch was not taken up with
/// it (ffh-ai reads three memories, docs/AI.md "Diplomacy").
pub fn ai_willing_to_talk(g: &Game, ai: PlayerId, other: PlayerId) -> bool {
    let (team, their) = (g.players[ai].team, g.players[other].team);
    if their == team || g.teams[their].vassal[team] || g.teams[team].vassal[their] {
        return true;
    }
    if g.team_is_human(team) {
        return false;
    }
    // Not in C++: it answers a demand it cannot refuse (docs/VASSALS.md, section 7).
    if g.team_capitulation_due(team, their) {
        return true;
    }
    if g.at_war(team, their) {
        let threshold = g.players[ai].personality_type.map_or(0, |l| g.d.leader_heads[l].refuse_to_talk_war_threshold);
        let mut refuse = threshold * if g.team_ai_is_chosen_war(team, their) { 2 } else { 1 };
        let ours = 1 + g.teams[team].ai_war_success[their];
        let theirs = 1 + g.teams[their].ai_war_success[team];
        if theirs > ours * 2 {
            refuse *= 20 + (80 * ours * 2) / theirs.max(1);
            refuse /= 100;
        }
        if g.teams[team].ai_at_war_counter[their] < refuse {
            return false;
        }
        if g.team_is_a_vassal(team) {
            return false;
        }
    }
    true
}

/// Why the human cannot trade with `with` (or `Ok`): a met, alive civilization it can contact
/// and that is willing to talk ([`ai_willing_to_talk`]).
/// Met as `v` knows it: a command's check passes a viewer without debug reveal.
pub fn contact(v: &Viewer, with: PlayerId) -> Result<(), String> {
    let (g, h) = (v.g, v.h);
    if !g.is_civ_player_slot(with) || with == h || g.player_is_barbarian(with) {
        return Err(format!("{} is not another civilization.", crate::view::player_name(g, with)));
    }
    if !g.players[with].alive || !v.player_met(with) {
        return Err(if g.players[with].alive { "You have not met that civilization.".to_string() } else { format!("{} is dead.", crate::view::player_name(g, with)) });
    }
    if !g.player_can_contact(h, with) {
        return Err(contact_refusal(g, h, with));
    }
    if !g.players[with].human && !ai_willing_to_talk(g, with, h) {
        return Err(format!("{} refuses to talk.", crate::view::player_name(g, with)));
    }
    Ok(())
}

/// Why `h` cannot contact `with` (`player_can_contact` refuses; both alive, met, not
/// barbarians): the check that fails, in the gate's order.
fn contact_refusal(g: &Game, h: PlayerId, with: PlayerId) -> String {
    let (t, o) = (g.players[h].team, g.players[with].team);
    let name = crate::view::player_name(g, with);
    if g.player_is_minor_civ(h) || g.player_is_minor_civ(with) {
        return format!("{name} is a minor civilization: no diplomacy.");
    }
    if g.player_is_crusade_host(h) || g.player_is_crusade_host(with) {
        return "A crusade's Host has no diplomacy.".to_string();
    }
    if t != o && g.at_war(t, o) {
        if g.player_is_no_diplomacy_with_enemies(h) {
            return "Your civilization has no diplomacy with its enemies.".to_string();
        }
        if g.player_is_no_diplomacy_with_enemies(with) {
            return format!("{name} has no diplomacy with its enemies.");
        }
        if let Some(r) = g.team_war_peace_refusal(t, o, false) {
            return crate::view::reasons::war_refusal_text(g, t, o, r);
        }
        if (g.players[h].human || g.players[with].human) && g.is_option(GameOptionType::GAMEOPTION_ALWAYS_WAR) {
            return "Always War is on in this game.".to_string();
        }
    }
    if g.players[h].temp_player_timer > 0 {
        return "A temporary civilization has no diplomacy.".to_string();
    }
    format!("{name} cannot be contacted.")
}

/// `trade {with}`: the trade tables both ways (`we_give` from the human's table, `they_give`
/// from theirs), with denials and the gold maxima; and `tribute`, the gifts and demands between the two
/// (ffh-core `tribute`): what `with` recorded of the human's gifts (`value`, the `relations` they
/// give) and of the demands it paid (`value`, `relations`, `pause`: turns before it pays
/// another), with the rules' constants.
pub fn trade(v: &Viewer, with: PlayerId) -> Result<Json, QueryErr> {
    let g = v.g;
    if !g.is_civ_player_slot(with) || with == v.h || g.player_is_barbarian(with) || !v.player_met(with) {
        return Err(invalid(format!("field `with`: player {} is not a civilization the human knows", with.0)));
    }
    let can = contact(v, with);
    let (ours, theirs) = if can.is_ok() { (trade_table(g, v.h, with), trade_table(g, with, v.h)) } else { (Vec::new(), Vec::new()) };
    let troops = if can.is_ok() { troops(v, with) } else { Json::Null };
    let we_give: Vec<Json> = ours.iter().map(|t| item_json(g, with, v.h, with, t)).collect();
    let they_give: Vec<Json> = theirs.iter().map(|t| item_json(g, with, with, v.h, t)).collect();
    Ok(crate::jobj! {
        "with" => with,
        "contact" => can.is_ok(),
        "why_not" => can.err(),
        "war" => g.at_war(v.team, g.players[with].team),
        // A raid war (docs/RAIDS.md, 13.14): `war` is true in it too.
        "raid_war" => if g.team_in_raid_war(v.team, g.players[with].team) { crate::view::raid_war::relation(g, v.team, g.players[with].team) } else { Json::Null },
        "we_give" => Json::Arr(we_give),
        "they_give" => Json::Arr(they_give),
        "troops" => troops,
        "tribute" => tribute_json(g, with, v.h),
    })
}

fn tribute_json(g: &Game, ai: PlayerId, h: PlayerId) -> Json {
    use ffh_core::tribute::*;
    let (gift_relations, demand_relations) = g.tribute_relations(ai, h);
    crate::jobj! {
        "turns" => TRIBUTE_TURNS,
        "gifts" => crate::jobj! {
            "value" => g.gifts_value(ai, h),
            "relations" => gift_relations,
            // `[threshold, relations]` per step, increasing: the relations a total value at or
            // above the threshold gives (the rules' `gift_steps`).
            "steps" => Json::Arr(g.gift_steps().into_iter().map(|(at, n)| Json::Arr(vec![Json::from(at), Json::from(n)])).collect()),
        },
        "demands" => crate::jobj! {
            "value" => g.demands_value(ai, h),
            "relations" => demand_relations,
            "pause" => g.demand_pause(ai, h),
            "pause_turns" => DEMAND_PAUSE_TURNS,
        },
    }
}

/// `trade_answer {with, give, get}`: what `with` answers if the human proposes this deal now (the
/// diplomacy screen shows it while the deal is put together): `accept`, and the `margin` and
/// `why` of its judgement (`Controller::judge_offer`). A deal `propose_deal` refuses outright is
/// refused with that refusal as `why`; a human's answer is not known (`accept` null). When the
/// deal asks `with` for gold, `gold` is its value for that amount and its make-up (`value`,
/// `note`: the trade query gives gold's value for one gold).
pub fn trade_answer(v: &Viewer, with: PlayerId, give: &[TradeData], get: &[TradeData]) -> Result<Json, QueryErr> {
    let g = v.g;
    if !g.is_civ_player_slot(with) || with == v.h || g.player_is_barbarian(with) || !v.player_met(with) {
        return Err(invalid(format!("field `with`: player {} is not a civilization the human knows", with.0)));
    }
    if g.players[with].human {
        return Ok(crate::jobj! { "accept" => Json::Null, "margin" => Json::Null, "why" => Json::Null });
    }
    let verdict = match check_deal(g, v.h, with, give, get) {
        Ok(()) => g.controller(with).judge_offer(g, with, v.h, give, get),
        Err(e) => ffh_core::controller::OfferVerdict { accept: false, margin: None, why: Some(e.detail()) },
    };
    let mut j = crate::jobj! { "accept" => verdict.accept, "margin" => verdict.margin, "why" => verdict.why };
    // The gold the deal asks of `with`: its value for the amount on the table (an AI's price
    // of its gold rises with the amount), negative as the trade query's values of what it gives.
    let amount: i32 = get.iter().filter(|t| t.item_type == TradeableItem::TRADE_GOLD).map(|t| t.data).sum();
    if amount > 0 {
        let c = g.controller(with);
        let item = item(TradeableItem::TRADE_GOLD, amount);
        j.set(
            "gold",
            crate::jobj! {
                "value" => c.trade_value(g, with, v.h, &item, false).map_or(Json::Null, |x| Json::from(-x)),
                "note" => c.trade_note(g, with, v.h, &item, false),
            },
        );
    }
    Ok(j)
}

/// Troops (docs/CRUSADE.md, "Allied loans"), the crusades' item of the deal: a loan of
/// units, sent as `propose_loan` with the rest of the deal as its `give` / `get`. Each way --
/// `lend` (the human lends to `with`) and `borrow` (`with` lends to the human) -- the teams the
/// loan could be against (the borrower's enemies outside the lender's bloc), or `why_not` when there
/// are none; `lend` lists the human's units that can be lent. How much `with` can spare is its
/// own business: its answer says.
fn troops(v: &Viewer, with: PlayerId) -> Json {
    use ffh_core::crusade::loan::{LoanError, LoanMission, LoanTerms};
    let g = v.g;
    let way = |lender: PlayerId, borrower: PlayerId| -> Json {
        let mut targets = Vec::new();
        let mut why: Option<LoanError> = None;
        for t in g.civ_team_ids() {
            let terms = LoanTerms { lender, borrower, target: t, mission: LoanMission::Attack, strength: 1, duration: 1 };
            match g.loan_check(&terms) {
                Ok(()) | Err(LoanError::NotEnoughUnits) => targets.push(t),
                Err(LoanError::NotAtWar | LoanError::BadTerms) => {}
                Err(e) => why = why.or(Some(e)),
            }
        }
        let why_not = if !targets.is_empty() {
            None
        } else {
            Some(why.map_or_else(|| "the borrower is at war with no one the lender may lend against".to_string(), crate::command::loan_error))
        };
        crate::jobj! { "targets" => targets, "why_not" => why_not }
    };
    let mut lend = way(v.h, with);
    let units: Vec<Json> = g.players[v.h]
        .units
        .iter()
        .copied()
        .filter(|&u| g.units.contains(u) && g.crusade_unit_lendable(u))
        .map(|u| crate::jobj! { "unit" => u, "type" => Json::idx(g.units[u].unit_type), "strength" => g.crusade_unit_force(u), "x" => g.units[u].x, "y" => g.units[u].y })
        .collect();
    lend.set("units", Json::Arr(units));
    lend.set("lending", crate::view::casus_belli::lending(g));
    crate::jobj! {
        "lend" => lend,
        "borrow" => way(with, v.h),
        "max_turns" => ffh_core::crusade::speed_turns(g, g.crusade_rules().loan_max_turns),
    }
}

/// A trade item for people: its kind, and what it names (`Resources: Wine`).
fn item_label(g: &Game, t: &TradeData) -> String {
    let d = g.d;
    let kind = crate::names::display(d, t.item_type);
    let n = t.data;
    let ok = |len: usize| n >= 0 && (n as usize) < len;
    let what = match t.item_type {
        TradeableItem::TRADE_RESOURCES if ok(d.bonuses.len()) => Some(crate::names::display(d, BonusType::from_usize(n as usize)).into_owned()),
        TradeableItem::TRADE_CIVIC if ok(d.civics.len()) => Some(crate::names::display(d, CivicType::from_usize(n as usize)).into_owned()),
        TradeableItem::TRADE_RELIGION if ok(d.religions.len()) => Some(crate::names::display(d, ReligionType::from_usize(n as usize)).into_owned()),
        TradeableItem::TRADE_CITIES => (n >= 0).then(|| CityId(n as u32)).filter(|&c| g.cities.contains(c)).map(|c| crate::view::city_name(g, c)),
        _ => None,
    };
    match what {
        Some(w) => format!("{kind}: {w}"),
        None => kind.into_owned(),
    }
}

/// The deal checks of `propose_deal` (the diplomacy screen only offers these): `to` can be
/// contacted and is willing to talk ([`contact`]); something is traded; every item is in its
/// side's trade table (gold and gold per turn as an amount from 1 to the side's maximum), not
/// twice, and passes `canTradeItem(.., bTestDenial = true)`; a dual item (peace treaty, open
/// borders, defensive pact, permanent alliance) is on both sides, as the screen puts it; at war,
/// the deal carries the peace treaty or a capitulation (see the module docs).
pub fn check_deal(g: &Game, h: PlayerId, to: PlayerId, give: &[TradeData], get: &[TradeData]) -> Result<(), crate::command::CmdErr> {
    use crate::command::CmdErr;
    if to.idx() >= g.num_players() {
        return Err(CmdErr::Invalid(format!("field `to`: player {} out of range", to.0)));
    }
    // A command acts on the rules' state: debug reveal does not make an unmet civilization met.
    contact(&Viewer::new(g, h, false), to).map_err(CmdErr::Cannot)?;
    if give.is_empty() && get.is_empty() {
        return Err(CmdErr::Invalid("an empty deal".into()));
    }
    let side = |list: &[TradeData], from: PlayerId, other: PlayerId, field: &str| -> Result<(), CmdErr> {
        let table = trade_table(g, from, other);
        for (i, t) in list.iter().enumerate() {
            if list[..i].iter().any(|u| u.item_type == t.item_type && u.data == t.data) || (Deal::is_gold(t.item_type) && list[..i].iter().any(|u| u.item_type == t.item_type)) {
                return Err(CmdErr::Invalid(format!("field `{field}`: {} twice", crate::names::name(g.d, t.item_type))));
            }
            let listed = match t.item_type {
                TradeableItem::TRADE_GOLD | TradeableItem::TRADE_GOLD_PER_TURN => {
                    let max = if t.item_type == TradeableItem::TRADE_GOLD { max_gold(g, from, other) } else { max_gold_per_turn(g, from, other) };
                    if !(1..=max).contains(&t.data) {
                        return Err(CmdErr::Cannot(format!("{}: {}, from 1 to {max}.", item_label(g, t), t.data)));
                    }
                    table.iter().any(|u| u.item_type == t.item_type)
                }
                _ => table.iter().any(|u| u.item_type == t.item_type && u.data == t.data),
            };
            if !listed {
                return Err(CmdErr::Cannot(format!("{} is not on {} side of the table.", item_label(g, t), if field == "give" { "your" } else { "their" })));
            }
            if !g.player_can_trade_item(from, other, t, true) {
                return Err(CmdErr::Cannot(format!("{} cannot be traded now.", item_label(g, t))));
            }
        }
        Ok(())
    };
    side(give, h, to, "give")?;
    side(get, to, h, "get")?;
    for (list, other, field) in [(give, get, "give"), (get, give, "get")] {
        for t in list {
            if Deal::is_dual(t.item_type, false) && !other.iter().any(|u| u.item_type == t.item_type) {
                return Err(CmdErr::Invalid(format!(
                    "field `{field}`: {} goes on both sides of a deal",
                    crate::names::name(g.d, t.item_type)
                )));
            }
        }
    }
    // At war every deal makes peace (`CvDeal::addTrades`): it has to be a peace deal.
    if g.at_war(g.players[h].team, g.players[to].team) {
        let has = |kind: TradeableItem| give.iter().chain(get).any(|t| t.item_type == kind);
        if !has(TradeableItem::TRADE_PEACE_TREATY) && !has(TradeableItem::TRADE_SURRENDER) {
            return Err(CmdErr::Invalid("at war a deal makes peace: it needs the peace treaty (both sides) or a capitulation".into()));
        }
    }
    Ok(())
}

/// A trade item from the protocol: `{"item": TRADE_X or index, "data": n}` (`data` 0 when
/// absent).
pub fn trade_item_from_json(d: &GameData, j: &Json) -> Result<TradeData, crate::json::FieldError> {
    let item_type = crate::names::field::<TradeableItem>(d, j, "item")?;
    Ok(item(item_type, j.get_or("data", 0)?))
}

pub fn trade_item_json(t: &TradeData) -> Json {
    crate::jobj! { "item" => Json::idx(t.item_type), "data" => t.data }
}
