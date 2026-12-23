//! Diplomacy trade valuation: what a resource (bonus), gold, or gold-per-turn is worth in a deal,
//! and whether we will give a resource away. A port of the `CvPlayerAI` trade functions
//! (`AI_bonusTradeVal`, `AI_bonusTrade`, `AI_dealVal`, `AI_goldTradeValuePercent`,
//! `AI_goldPerTurnTradeVal`), and the price of the one-off gold an AI gives ([`gold_give_cost`]),
//! which replaces C++ `AI_maxGoldTrade`'s cap: the AI's own deals offer what it can afford
//! ([`gold_affordable`]), and a deal that asks it for gold pays that price ([`give_val`]).
//!
//! The heavy part -- the value of *holding* a resource (`AI_bonusVal`/`AI_baseBonusVal`, the
//! unit/building enablement scan, the FfH mana and evil-resource terms) -- is already ported
//! faithfully in `ffh-core` (`Game::player_ai_bonus_val`); this module is the thin trade layer on
//! top. Integer math mirrors the DLL exactly (each `/ 100` truncates at that step).
//!
//! Deviations from the C++, forced by what ffh-core has ported (see docs/PORTING.md):
//! - Technology is in no deal (docs/PORTING.md "Changes from FFH2"), so `AI_techTradeVal` has no
//!   counterpart.
//! - `AI_isFinancialTrouble` is simplified to `production::financial_trouble`.
//! - `AI_getAttitude` is this AI's own `diplomacy::attitude` (the C++ attitude machinery is not
//!   ported); it returns the right enum, so the refuse-threshold comparisons are faithful in shape.

use ffh_core::game::Game;
use ffh_core::ids::*;
use ffh_core::structs::TradeData;
use ffh_data::*;

use crate::diplomacy::attitude;

/// A resource (bonus) trade item.
pub fn bonus_item(b: BonusType) -> TradeData {
    TradeData { item_type: TradeableItem::TRADE_RESOURCES, data: b.i(), offering: false, hidden: false }
}

/// A one-off gold trade item of `amount` gold.
pub fn gold_item(amount: i32) -> TradeData {
    TradeData { item_type: TradeableItem::TRADE_GOLD, data: amount, offering: false, hidden: false }
}

/// C++ `AI_goldTradeValuePercent` (200, or 300 when broke): `valuation::gold_deal_percent`, 200%
/// for a gold worth a beaker, from the finance state (Phase 4b, gold's function).
pub fn gold_trade_value_percent(g: &Game, p: PlayerId) -> i32 {
    crate::valuation::gold_deal_percent(g, p)
}

/// C++ `AI_goldPerTurnTradeVal`: gold-per-turn valued over a peace-treaty's length, in the same
/// units as a one-off gold value.
pub fn gold_per_turn_trade_val(g: &Game, p: PlayerId, gpt: i32) -> i32 {
    let mut v = gpt * g.d.defines.peace_treaty_length;
    v = v * gold_trade_value_percent(g, p) / 100;
    v
}

/// C++ `AI_bonusTradeVal`: the value, to player `p` trading with `other`, of a single resource in a
/// deal. `change` is +1 when `p` gains the bonus, -1 when it loses it (passed to the ported
/// `player_ai_bonus_val`). Scaled by the smaller of the two empires (small empires value a resource
/// less), by the resource's data `ai_trade_modifier`, halved if `other` is our non-capitulated
/// vassal, and spread over a treaty's length. Mana outlawed for `p` is no gain (`mana::outlawed`).
pub fn bonus_trade_val(g: &Game, p: PlayerId, bonus: BonusType, other: PlayerId, change: i32) -> i32 {
    if change > 0 && crate::mana::outlawed(g, p, bonus) {
        return 0;
    }
    let mut v = crate::ext::bonus_trade_value(g, p, bonus, change, g.player_ai_bonus_val(p, bonus, change)); // trait-play
    let cities = g.players[p].num_cities().min(g.players[other].num_cities());
    v = v * ((cities + 3) * 30) / 100;
    v = v * (g.d.bonuses[bonus].ai_trade_modifier + 100).max(0) / 100;
    let (team, ot) = (g.players[p].team, g.players[other].team);
    if g.teams[ot].vassal[team] && !g.teams[ot].capitulated {
        v /= 2;
    }
    v * g.d.defines.peace_treaty_length
}

/// Does any unit or building anywhere take `bonus` as a prerequisite (and-bonus or one of its
/// or-bonuses)? A "strategic" resource -- one that unlocks something -- which the AI guards more
/// jealously than a mere happiness/health resource. Scans all content (not civ-filtered), as C++
/// `AI_bonusTrade` does.
fn is_strategic(g: &Game, bonus: BonusType) -> bool {
    let d = g.d;
    d.units.keys().any(|u| {
        let info = &d.units[u];
        info.prereq_and_bonus == Some(bonus) || info.prereq_or_bonuses.iter().any(|&b| b == bonus)
    }) || d.buildings.keys().any(|b| {
        let info = &d.buildings[b];
        info.prereq_and_bonus == Some(bonus) || info.prereq_or_bonuses.iter().any(|&x| x == Some(bonus))
    })
}

/// C++ `AI_bonusTrade`: may player `p` give `bonus` to `other`? `None` is NO_DENIAL (yes). The AI
/// never gives a resource to its worst enemy, nor a strategic/happiness/health resource to a civ it
/// does not like well enough (the leader's per-category refuse thresholds, eased by one step toward
/// a civ of our alignment or state religion -- the FfH "better diplomacy" tweak). A resource
/// the recipient already has earns no thanks (NO_GAIN), so it is not offered. (Corporations are
/// absent in FfH 0.41, so `player_ai_corporation_bonus_val` is always 0 and those C++ branches are
/// dead -- transcribed literally, the zeros collapse them.)
pub fn bonus_trade_denial(g: &Game, p: PlayerId, bonus: BonusType, other: PlayerId) -> Option<DenialType> {
    let (team, ot) = (g.players[p].team, g.players[other].team);
    if g.teams[team].vassal[ot] || g.at_war(team, ot) || team == ot {
        return None;
    }
    // The receiver already has it (corporation value is always 0 without corporations).
    if g.player_get_num_available_bonuses(other, bonus) > 0 && g.player_ai_corporation_bonus_val(other, bonus) <= 0 {
        return Some(if g.players[other].human { DenialType::DENIAL_JOKING } else { DenialType::DENIAL_NO_GAIN });
    }
    if g.players[p].human {
        return None;
    }
    if g.teams[team].ai_worst_enemy == Some(ot) {
        return Some(DenialType::DENIAL_WORST_ENEMY);
    }
    if g.player_ai_corporation_bonus_val(p, bonus) > 0 {
        return Some(DenialType::DENIAL_JOKING); // dead without corporations
    }
    let att = attitude(g, p, other).i();
    // FfH: one step more generous toward a civ of our alignment or our religion (it read the
    // favourite religion, which this AI never sets: the state religion stands for it).
    let faith = g.player_get_state_religion(p);
    let same = g.players[other].alignment == g.players[p].alignment || (faith.is_some() && g.player_get_state_religion(other) == faith);
    let i_mod = i32::from(same);
    let leader = g.players[p].personality_type.map(|l| &g.d.leader_heads[l]);
    let refuse = |thr: Option<AttitudeType>| att + i_mod <= opt_to_i32(thr);
    if is_strategic(g, bonus) && leader.is_some_and(|l| refuse(l.strategic_bonus_refuse_attitude_threshold)) {
        return Some(DenialType::DENIAL_ATTITUDE);
    }
    if g.d.bonuses[bonus].happiness > 0 && leader.is_some_and(|l| refuse(l.happiness_bonus_refuse_attitude_threshold)) {
        return Some(DenialType::DENIAL_ATTITUDE);
    }
    if g.d.bonuses[bonus].health > 0 && leader.is_some_and(|l| refuse(l.health_bonus_refuse_attitude_threshold)) {
        return Some(DenialType::DENIAL_ATTITUDE);
    }
    None
}

/// Does a trade list contain gold or gold-per-turn? Used to refuse gold-for-gold.
pub fn is_gold_deal(list: &[TradeData]) -> bool {
    list.iter().any(|t| matches!(t.item_type, TradeableItem::TRADE_GOLD | TradeableItem::TRADE_GOLD_PER_TURN))
}

/// C++ `AI_dealVal`: the total value, to player `p` trading with `other`, of everything in `list`
/// (what `p` would receive). `change` is +1 for a gain, -1 for a loss (passed through to the
/// per-resource value). Values resources, gold, gold-per-turn, a war on a third party (our price to declare it)
/// and maps (`prices::map_value`: what `other`'s map shows `p` that it has not seen); every other
/// kind is valued 0. `diplomacy::judge_offer` prices peace treaties and pacts by its own branches
/// and what it gives of the kinds of `prices::give_price` at those prices, and takes those kinds
/// at this 0 when it receives them. The at-war `AI_endWarVal` term is unreachable on the
/// resource/gold paths (they are gated to peacetime), so it is omitted.
pub fn deal_val(g: &Game, p: PlayerId, other: PlayerId, list: &[TradeData], ignore_annual: bool, change: i32) -> i32 {
    let team = g.players[p].team;
    let mut value = 0;
    for item in list {
        match item.item_type {
            TradeableItem::TRADE_RESOURCES => {
                if !ignore_annual {
                    value += bonus_trade_val(g, p, BonusType::from_usize(item.data as usize), other, change);
                }
            }
            TradeableItem::TRADE_GOLD => {
                value += item.data * gold_trade_value_percent(g, p) / 100;
            }
            TradeableItem::TRADE_GOLD_PER_TURN => {
                if !ignore_annual {
                    value += gold_per_turn_trade_val(g, p, item.data);
                }
            }
            // C++ `AI_dealVal` TRADE_WAR (CvPlayerAI.cpp:6877): what `p` charges to declare war on
            // the item's target team as a favour to `other` -- our price for a war bribe.
            TradeableItem::TRADE_WAR => {
                value += crate::diplomacy::declare_war_trade_val(g, team, TeamId(item.data as u8), g.players[other].team);
            }
            TradeableItem::TRADE_MAPS => {
                value += crate::prices::map_value(g, g.players[other].team, team);
            }
            // Other kinds (cities, civics, ...) are valued 0 here: `judge_offer` prices what it
            // gives of them (`prices::give_price`) and counts them 0 when it receives them.
            _ => {}
        }
    }
    value
}

/// What trade item `item` is worth in a deal between `p` and `other` as `p` weighs it
/// (`diplomacy::judge_offer`): its value to the side that receives it (`p` when `p_gets`), the
/// [`deal_val`] of the item alone, a peace treaty at the end-war value; gold and gold per turn for
/// the amount in `item.data` (gold `p` gives at [`give_val`]: its price to `p` when that is more,
/// `None` for gold it keeps). An item of the kinds of [`crate::prices::give_price`] that `p` gives
/// is worth its price to `p` (what giving it costs), `None` when `p` refuses it at any price.
/// `None` also for an item `p` puts no price on: received, it adds nothing to a deal; asked of
/// `p`, `judge_offer` refuses the deal (pacts excepted, judged by their own rule).
pub fn item_value(g: &Game, p: PlayerId, other: PlayerId, item: &TradeData, p_gets: bool) -> Option<i32> {
    let (to, from) = if p_gets { (p, other) } else { (other, p) };
    if !p_gets && crate::prices::is_give_kind(item.item_type) {
        return crate::prices::give_price(g, p, other, item)?.ok();
    }
    if !p_gets && item.item_type == TradeableItem::TRADE_GOLD {
        return give_val(g, p, other, std::slice::from_ref(item)).ok().map(|v| v.clamp(i32::MIN as i64, i32::MAX as i64) as i32);
    }
    match item.item_type {
        TradeableItem::TRADE_PEACE_TREATY => Some(crate::diplomacy::end_war_val_seen(g, g.players[to].team, g.players[from].team)),
        TradeableItem::TRADE_RESOURCES | TradeableItem::TRADE_GOLD | TradeableItem::TRADE_GOLD_PER_TURN | TradeableItem::TRADE_WAR | TradeableItem::TRADE_MAPS => {
            Some(deal_val(g, to, from, std::slice::from_ref(item), false, 1))
        }
        _ => None,
    }
}

/// The marginal price of the last coin of a player's need band, at its floor, in multiples of the
/// price of its spare gold ([`GoldGive::cost`]). A judgment parameter (docs/AI.md, "Resources and
/// gold").
pub const GOLD_LAST_COIN_X: i64 = 4;

/// The refusal of gold below the giver's floor ([`give_val`]).
pub const GOLD_KEPT: &str = "gold they keep";

/// The gold `p`'s own decisions work with above its floor ([`crate::ext::gold_floor`]): the
/// spenders' reserve (30 plus 5 a city: `empire::hurry`, `cards_economy::reserve`) plus its
/// deficit paid over the horizon (the reserve `valuation::gold_points_of` reads), or what it saves
/// toward above the floor ([`crate::ext::gold_target`]) when that is more. Never negative.
pub fn gold_need(g: &Game, p: PlayerId) -> i32 {
    let reserve = 30 + 5 * g.players[p].cities.len() as i32 + crate::finance::state(g, p).deficit() * crate::valuation::horizon(g);
    reserve.max(crate::ext::gold_target(g, p) - crate::ext::gold_floor(g, p)).max(0)
}

/// How an amount of one-off gold out of a treasury is priced ([`gold_give_parts`]): the coins
/// taken from its spare gold, and the depths `a..b` of the coins taken from its need band of
/// `need` coins (0 at the band's top, `need` at the floor), at `pct` percent of face for spare
/// gold.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GoldGive {
    pub spare: i64,
    pub a: i64,
    pub b: i64,
    pub need: i64,
    pub pct: i64,
}

impl GoldGive {
    /// What the gold costs its giver in deal points: the spare coins at `pct` percent of face, the
    /// coins of the need band at a marginal price rising linearly from `pct` at the band's top to
    /// [`GOLD_LAST_COIN_X`] times `pct` at the floor: `pct x (spare + (b - a) + (X - 1) x (b^2 -
    /// a^2) / 2 need) / 100`, the integral, over one division (one truncation).
    pub fn cost(&self) -> i64 {
        let n2 = 2 * self.need.max(1);
        let band = if self.b > self.a { (self.b - self.a) * n2 + (GOLD_LAST_COIN_X - 1) * (self.b * self.b - self.a * self.a) } else { 0 };
        self.pct * (self.spare * n2 + band) / (100 * n2)
    }

    /// The marginal price at band depth `d`, in percent of face.
    fn pct_at(&self, d: i64) -> i64 {
        self.pct + self.pct * (GOLD_LAST_COIN_X - 1) * d / self.need.max(1)
    }

    /// The make-up, for the trade screen: "300 spare at 200%, 120 of their reserve at 200-440%".
    pub fn note(&self) -> String {
        let mut parts = Vec::new();
        if self.spare > 0 {
            parts.push(format!("{} spare at {}%", self.spare, self.pct));
        }
        if self.b > self.a {
            parts.push(format!("{} of their reserve at {}-{}%", self.b - self.a, self.pct_at(self.a), self.pct_at(self.b)));
        }
        parts.join(", ")
    }
}

/// The pricing of `amount` gold out of a treasury of `gold` with floor `floor`, need band `need`
/// ([`gold_need`]) and deal percentage `pct` ([`gold_trade_value_percent`]): the spare coins
/// first, then down the band. `None` when the amount reaches below the floor (gold it keeps is not
/// for sale). A pure function, so it is tested without a game.
pub fn gold_give_parts(gold: i32, floor: i32, need: i32, pct: i32, amount: i32) -> Option<GoldGive> {
    let (gold, floor, need, amount) = (gold as i64, floor as i64, need.max(0) as i64, amount.max(0) as i64);
    if amount > 0 && amount > gold - floor {
        return None;
    }
    let spare = amount.min((gold - floor - need).max(0));
    // A treasury already inside its band: its first coin is that deep.
    let a = (floor + need - gold).max(0);
    let b = a + (amount - spare);
    Some(GoldGive { spare, a, b, need, pct: pct.max(0) as i64 })
}

/// What `amount` one-off gold out of `p`'s treasury costs `p`, in deal points: its spare gold
/// (above its floor and [`gold_need`]) at [`gold_trade_value_percent`] of face, the gold it needs
/// dearer the deeper it goes ([`GoldGive::cost`]). `None` when `amount` reaches below its floor
/// ([`crate::ext::gold_floor`]).
pub fn gold_give_cost(g: &Game, p: PlayerId, amount: i32) -> Option<i64> {
    gold_give(g, p, amount).map(|x| x.cost())
}

fn gold_give(g: &Game, p: PlayerId, amount: i32) -> Option<GoldGive> {
    gold_give_parts(g.players[p].gold, crate::ext::gold_floor(g, p), gold_need(g, p), gold_trade_value_percent(g, p), amount)
}

/// The most gold whose cost ([`gold_give_parts`]) is at most `budget`, rounded down to a multiple
/// of `rem`: a binary search over `0..=gold - floor` (the cost rises with the amount).
pub fn gold_affordable_of(gold: i32, floor: i32, need: i32, pct: i32, budget: i64, rem: i32) -> i32 {
    if budget < 0 {
        return 0;
    }
    let cost = |n: i32| gold_give_parts(gold, floor, need, pct, n).map_or(i64::MAX, |x| x.cost());
    let (mut lo, mut hi) = (0, (gold - floor).max(0));
    while lo < hi {
        let mid = lo + (hi - lo + 1) / 2;
        if cost(mid) <= budget {
            lo = mid;
        } else {
            hi = mid - 1;
        }
    }
    lo - lo.rem_euclid(rem.max(1))
}

/// The most one-off gold `p` gives for `budget` deal points ([`gold_give_cost`] at most
/// `budget`), rounded down to a multiple of `diplomacy_value_remainder`: what its own deals pay in
/// gold (a peace tribute, a war bribe).
pub fn gold_affordable(g: &Game, p: PlayerId, budget: i64) -> i32 {
    gold_affordable_of(g.players[p].gold, crate::ext::gold_floor(g, p), gold_need(g, p), gold_trade_value_percent(g, p), budget, g.d.defines.diplomacy_value_remainder)
}

/// What `we_give` (what `p` gives `to`) is worth in a deal as `p` weighs it: [`deal_val`] (its
/// worth to `to`), the one-off gold counted at what it costs `p` ([`gold_give_cost`]) when that is
/// more. `Err` ([`GOLD_KEPT`]) when the gold reaches below `p`'s floor. Gold `p` receives stays at
/// [`deal_val`]: the giver's needs are not the receiver's to price, and a human's are unknown.
pub fn give_val(g: &Game, p: PlayerId, to: PlayerId, we_give: &[TradeData]) -> Result<i64, &'static str> {
    let all = deal_val(g, to, p, we_give, false, 1) as i64;
    let gold: Vec<TradeData> = we_give.iter().filter(|t| t.item_type == TradeableItem::TRADE_GOLD).cloned().collect();
    if gold.is_empty() {
        return Ok(all);
    }
    let worth = deal_val(g, to, p, &gold, false, 1) as i64;
    let cost = gold_give_cost(g, p, gold.iter().map(|t| t.data).sum()).ok_or(GOLD_KEPT)?;
    Ok(all - worth + worth.max(cost))
}

/// For the trade screen: the make-up of the value of `amount` gold `p` gives `to` ([`give_val`]);
/// with no amount, how `p` prices its gold. `None` for gold it keeps.
pub fn gold_give_note(g: &Game, p: PlayerId, to: PlayerId, amount: i32) -> Option<String> {
    let pct = gold_trade_value_percent(g, p);
    if amount <= 0 {
        let (gold, floor, need) = (g.players[p].gold, crate::ext::gold_floor(g, p), gold_need(g, p));
        let spare = (gold - floor - need).max(0);
        let band = (gold - floor).max(0) - spare;
        let mut s = format!("Spare gold: {spare}, at {pct}% each. Their reserve: {need}, at {pct}% rising to {}% at its last gold", pct as i64 * GOLD_LAST_COIN_X);
        if band < need {
            s += &format!(" ({band} of it held)");
        }
        s += ".";
        if floor > 0 {
            s += &format!(" Kept: {floor}.");
        }
        return Some(s);
    }
    let parts = gold_give(g, p, amount)?;
    let worth = deal_val(g, to, p, &[gold_item(amount)], false, 1) as i64;
    let cost = parts.cost();
    Some(if worth > cost {
        format!("{worth}: its worth to you at {}% (their price: {cost}, {}).", gold_trade_value_percent(g, to), parts.note())
    } else {
        format!("{cost}: {}.", parts.note())
    })
}

/// Telemetry of a gold payment the AI builds (`gold_give` decisions): `{kind}_full` when it pays
/// what the deal asks, `{kind}_cut` when it pays less, `{kind}_none` when it pays nothing; the
/// value the gold paid.
pub(crate) fn tel_gold_give(g: &Game, p: PlayerId, kind: &str, wanted: i32, paid: i32) {
    if !g.telemetry.on() || wanted <= 0 {
        return;
    }
    let how = if paid >= wanted {
        "full"
    } else if paid > 0 {
        "cut"
    } else {
        "none"
    };
    g.tel_decision(p, "gold_give", &format!("{kind}_{how}"), "", paid as i64, || format!("{{\"wanted\":{wanted}}}"));
}

/// Build the loser's tribute (what they hand the winner) to close an end-war-value gap of `want`
/// value units, drawn from `loser`'s inventory: the gold worth the gap to the winner, or the most
/// an AI loser gives for the gap ([`gold_affordable`]: what the gold costs the loser) when that is
/// less (a human loser: the gold it has).
/// C++ `AI_doDiplo` peace construction (CvPlayerAI.cpp:835-900): a tech, then gold; here one-off
/// gold only (technology is in no deal: docs/PORTING.md "Changes from FFH2"). Cities are omitted
/// (`AI_cityTradeVal` unported).
///
/// Deviation from the C++ `AI_doDiplo` quirk (deliberate, recorded in docs/AI.md): the original
/// adds gold at FACE value to its own value balance (CvPlayerAI.cpp:863) because the proposing AI
/// then implements the deal unilaterally. Here AI-AI deals are judged by the *recipient's*
/// `consider_offer`, whose `deal_val` scales gold by `gold_trade_value_percent`
/// (`valuation::gold_deal_percent`, a median 200%). Built at face value the gold would read
/// mispriced by that factor and the recipient would refuse, so the feature would not fire. We
/// therefore build the gold that is *worth* the remaining gap under
/// `deal_val` -- the `AI_counterPropose` scaling (CvPlayerAI.cpp:7182) -- so the deal balances for
/// the judge. Returns the items the loser adds to their side of the deal.
pub fn peace_tribute(g: &Game, winner: PlayerId, loser: PlayerId, want: i32) -> Vec<TradeData> {
    let mut items = Vec::new();
    if want <= 0 {
        return items;
    }
    // Gold worth the gap to the winner under deal_val (see the deviation note above), at most the
    // gold that costs the loser the gap: what an AI loser's own judgment (`give_val`) accepts. A
    // human loser answers for itself and its needs are not ours to price: it is asked for the
    // gap, at most the gold it has.
    let pct = gold_trade_value_percent(g, winner).max(1);
    let wanted = want * 100 / pct;
    let most = if g.players[loser].human {
        let gold = g.players[loser].gold.max(0);
        gold - gold % g.d.defines.diplomacy_value_remainder.max(1)
    } else {
        gold_affordable(g, loser, want as i64)
    };
    let gold = wanted.min(most);
    tel_gold_give(g, loser, "peace_tribute", wanted, gold);
    if gold > 0 {
        let item = gold_item(gold);
        if g.player_can_trade_item(loser, winner, &item, true) {
            items.push(item);
        }
    }
    items
}

/// Build a deal for `p` to acquire a resource from `other`: the resource of theirs `p` most wants
/// and they can spare, paid for with the cheapest surplus resource of ours they would take for it
/// (a balanced swap), or -- failing that -- with gold, at the least price that clears their
/// valuation, offered only when that gold costs `p` ([`gold_give_cost`]) no more than the resource
/// is worth to it. Returns `(we_give, they_give)`, or `None` when there is
/// nothing worth acquiring (or no affordable payment). Deterministic: best wanted resource by value
/// then index, cheapest acceptable give likewise. The caller gates (peace, liking, contact cadence)
/// and runs `consider_offer` / `implement_deal`; `other`'s own `consider_offer` is the fairness
/// judge, so a thin or refused offer simply does nothing. We give only a genuine surplus
/// (`num_tradeable > 1`, keeping a copy) and never a resource [`bonus_trade_denial`] blocks.
pub fn buy_resource_offer(g: &Game, p: PlayerId, other: PlayerId) -> Option<(Vec<TradeData>, Vec<TradeData>)> {
    let get = g
        .d
        .bonuses
        .keys()
        .filter(|&b| {
            g.player_get_num_tradeable_bonuses(other, b) > 1
                && bonus_trade_val(g, p, b, other, 1) > 0
                && g.player_can_trade_item(other, p, &bonus_item(b), true)
        })
        .max_by_key(|&b| (bonus_trade_val(g, p, b, other, 1), std::cmp::Reverse(b)))?;
    let want = bonus_trade_val(g, p, get, other, 1);
    let give = g
        .d
        .bonuses
        .keys()
        .filter(|&b| {
            b != get
                && g.player_get_num_tradeable_bonuses(p, b) > 1
                && bonus_trade_denial(g, p, b, other).is_none()
                && g.player_can_trade_item(p, other, &bonus_item(b), true)
                && bonus_trade_val(g, other, b, p, 1) >= want
        })
        .min_by_key(|&b| (bonus_trade_val(g, other, b, p, 1), b));
    let ours = if let Some(give) = give {
        vec![bonus_item(give)]
    } else {
        let pct = gold_trade_value_percent(g, other).max(1);
        let mut gold = (want * 100 + pct - 1) / pct;
        let rem = g.d.defines.diplomacy_value_remainder.max(1);
        if gold % rem != 0 {
            gold += rem - gold % rem;
        }
        // Offered only when the gold costs us no more than the resource is worth to us (and the
        // rounding up to a clean multiple).
        let pct_p = gold_trade_value_percent(g, p) as i64;
        let paid = if gold_give_cost(g, p, gold).is_some_and(|c| c <= want as i64 + rem as i64 * pct_p / 100) { gold } else { 0 };
        tel_gold_give(g, p, "resource_buy", gold, paid);
        let item = gold_item(paid);
        if paid <= 0 || !g.player_can_trade_item(p, other, &item, true) {
            return None;
        }
        vec![item]
    };
    Some((ours, vec![bonus_item(get)]))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cost(gold: i32, floor: i32, need: i32, pct: i32, amount: i32) -> Option<i64> {
        gold_give_parts(gold, floor, need, pct, amount).map(|x| x.cost())
    }

    /// A leader merely Cautious towards a civilization keeps its strategic resources from it, unless
    /// they share their alignment or a state religion (having none is not sharing one).
    #[test]
    fn only_a_shared_alignment_or_religion_eases_the_refusal_of_a_resource() {
        let mut g = crate::testkit::one_landmass_game(35);
        let d = g.d;
        let (p, other) = (PlayerId(0), PlayerId(1));
        g.player_init_city(p, 4, 5, true, true);
        g.player_init_city(other, 14, 5, true, true);
        g.team_meet(g.players[p].team, g.players[other].team, false);
        let leader = d.t::<LeaderHeadType>("LEADER_CASSIEL");
        assert_eq!(d.leader_heads[leader].strategic_bonus_refuse_attitude_threshold, Some(AttitudeType::ATTITUDE_CAUTIOUS));
        g.players[p].human = false;
        g.players[p].personality_type = Some(leader);
        g.players[p].alignment = Some(AlignmentType::ALIGNMENT_NEUTRAL);
        g.players[other].alignment = Some(AlignmentType::ALIGNMENT_EVIL);
        for q in [p, other] {
            g.players[q].last_state_religion = None;
        }
        let bonus = d.t::<BonusType>("BONUS_IRON");
        assert!(is_strategic(&g, bonus) && g.player_get_num_available_bonuses(other, bonus) == 0);
        // The relation brought to 0 by the attitude modifier (counted half).
        let cautious = |g: &mut Game| {
            g.players[p].ai_attitude_extra[other] = 0;
            g.players[p].ai_attitude_extra[other] = -2 * crate::diplomacy::relation(g, p, other);
            assert_eq!(attitude(g, p, other), AttitudeType::ATTITUDE_CAUTIOUS);
        };
        cautious(&mut g);
        assert_eq!(bonus_trade_denial(&g, p, bonus, other), Some(DenialType::DENIAL_ATTITUDE));
        let faith = d.t::<ReligionType>("RELIGION_THE_ORDER");
        for q in [p, other] {
            g.players[q].state_religion_count = 1;
            g.players[q].last_state_religion = Some(faith);
        }
        cautious(&mut g);
        assert_eq!(bonus_trade_denial(&g, p, bonus, other), None, "our religion");
        g.players[other].last_state_religion = None;
        g.players[other].alignment = g.players[p].alignment;
        cautious(&mut g);
        assert_eq!(bonus_trade_denial(&g, p, bonus, other), None, "our alignment");
    }

    /// Spare gold costs its flat price; gold of the need band costs more, the deeper the dearer,
    /// up to [`GOLD_LAST_COIN_X`] times at the floor; gold below the floor is not for sale.
    #[test]
    fn the_price_of_gold_given() {
        // 1000 gold, floor 100, a need of 400: 500 spare.
        assert_eq!(cost(1000, 100, 400, 200, 500), Some(1000), "spare only: the flat price");
        assert_eq!(cost(1000, 100, 0, 200, 900), Some(1800), "no need: all spare");
        let band = cost(1000, 100, 400, 200, 600).unwrap() - cost(1000, 100, 400, 200, 500).unwrap();
        assert!(band > 200, "100 gold of the band cost more than spare gold: {band}");
        assert!(cost(1000, 100, 400, 200, 900).unwrap() - cost(1000, 100, 400, 200, 800).unwrap() > band, "deeper, dearer");
        // The last coin: a marginal price of X times the flat one.
        let last = GoldGive { spare: 0, a: 9_900, b: 10_000, need: 10_000, pct: 100 };
        assert!((last.cost() - 100 * GOLD_LAST_COIN_X).abs() <= 2, "{}", last.cost());
        assert_eq!(last.pct_at(10_000), 100 * GOLD_LAST_COIN_X);
        // The whole band at the mean of the two prices.
        assert_eq!(cost(400, 0, 400, 100, 400), Some(400 * (1 + GOLD_LAST_COIN_X) / 2));
        // A treasury already inside its band starts that deep.
        assert_eq!(gold_give_parts(300, 0, 400, 100, 100), Some(GoldGive { spare: 0, a: 100, b: 200, need: 400, pct: 100 }));
        // The floor.
        assert_eq!(cost(1000, 100, 400, 200, 901), None);
        assert!(cost(1000, 100, 400, 200, 900).is_some());
        assert_eq!(cost(50, 100, 0, 200, 1), None, "below its floor already");
        assert_eq!(cost(50, 100, 0, 200, 0), Some(0));
    }

    /// The cost rises with the amount, and each coin costs at least what the one before did (to
    /// the integer truncation).
    #[test]
    fn the_price_is_monotone_and_convex() {
        for (gold, floor, need, pct) in [(1000, 100, 400, 200), (700, 0, 900, 177), (2000, 300, 35, 300), (90, 0, 35, 86)] {
            let costs: Vec<i64> = (0..=gold - floor).map(|n| cost(gold, floor, need, pct, n).unwrap()).collect();
            for w in costs.windows(3) {
                assert!(w[1] >= w[0], "monotone: {gold} {floor} {need} {pct}: {w:?}");
                assert!((w[2] - w[1]) - (w[1] - w[0]) >= -1, "convex: {gold} {floor} {need} {pct}: {w:?}");
            }
            let step: Vec<i64> = costs.iter().step_by(25).copied().collect();
            for w in step.windows(3) {
                assert!(w[2] - w[1] >= w[1] - w[0] - 1, "convex over 25 coins: {w:?}");
            }
        }
    }

    /// [`gold_affordable_of`] is the cost's inverse: what it pays costs at most the budget, and a
    /// clean multiple more would cost more (or reach below the floor).
    #[test]
    fn affordable_gold_inverts_the_price() {
        for (gold, floor, need, pct) in [(1000, 100, 400, 200), (700, 0, 900, 177), (2000, 300, 35, 300)] {
            for budget in (0..6000).step_by(37) {
                let n = gold_affordable_of(gold, floor, need, pct, budget, 10);
                assert_eq!(n % 10, 0);
                assert!(cost(gold, floor, need, pct, n).unwrap() <= budget, "{budget}: {n}");
                assert!(cost(gold, floor, need, pct, n + 10).map_or(true, |c| c > budget), "{budget}: {n}");
            }
        }
        assert_eq!(gold_affordable_of(1000, 100, 400, 200, 1_000_000, 10), 900, "at most down to the floor");
        assert_eq!(gold_affordable_of(1000, 100, 400, 200, -5, 10), 0);
    }
}
