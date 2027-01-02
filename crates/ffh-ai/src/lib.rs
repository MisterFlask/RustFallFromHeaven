//! FFH2 AI: a new design (see docs/AI.md), not a port of the C++ AI.
//!
//! [`Ai`] implements [`ffh_core::Controller`]. Each turn (`play_turn`) it builds a
//! [`view::View`] (enemies, danger map), manages the empire (research, civics, religion,
//! sliders), diplomacy, then gives every group that needs orders one decision through the
//! rules' mission API, and finally casts end-of-turn spells as FfH's AI does. City
//! production is chosen when the rules ask (`choose_production`).
//!
//! All decisions are deterministic functions of the game state: the AI draws no random
//! numbers and its caches are recomputed whenever the turn changes.

use std::sync::{Arc, Mutex};

use ffh_core::controller::{Controller, ControllerRef, OfferVerdict};
use ffh_core::game::Game;
use ffh_core::ids::*;
use ffh_core::structs::*;
use ffh_data::*;

pub mod armies;
pub mod governor;
pub mod grand_plan;
pub mod situation;
pub mod automation;
pub mod campaign;
pub mod caravans;
pub mod casters;
pub mod cards;
pub mod cards_battle_arms;
pub mod cards_battle_magic;
pub mod cards_battle_more;
pub mod cards_deck_ui;
pub mod cards_economy;
pub mod cards_map_rules;
pub mod cards_new_civs;
pub mod cards_new_civs_2;
pub mod cards_world_spells;
pub mod cards_world_spells_2;
pub mod casting;
pub mod combat_sim;
pub mod city_plans;
pub mod civs;
pub mod code_effects;
pub mod council;
pub mod decision_log;
pub mod defense;
pub mod crusade;
pub mod diplomacy;
pub mod doom_sites;
pub mod draft;
pub mod economy;
pub mod empire;
pub mod ending;
pub mod esus;
pub mod horde;
pub mod ext;
pub mod events;
pub mod expansion;
pub mod finance;
pub mod forecast;
pub mod fortify;
pub mod invasion;
pub mod items;
pub mod lanun_khazad;
pub mod magic;
pub mod mana;
pub mod military;
pub mod military_alloc;
pub mod naval;
pub mod offers;
pub mod one_faith;
pub mod oracle;
pub mod outposts;
pub mod pacts;
pub mod predict;
pub mod plunder;
pub mod prices;
pub mod probes;
pub mod production;
pub mod production_alloc;
pub mod raids;
pub mod raid_wars;
pub mod reach;
pub mod research;
pub mod reserves;
pub mod sea_ice;
pub mod sites;
pub mod specialty;
pub mod squads;
pub mod stranded;
pub mod switches;
pub mod tech_plan;
pub mod threat;
#[cfg(test)]
mod sanity;
#[cfg(test)]
pub(crate) mod testkit;
pub mod trade;
pub mod traits;
pub mod unflagged;
pub mod units;
pub mod valuation;
pub mod values;
pub mod vassals;
pub mod victory;
pub mod warships;
pub mod wild_gates;
pub mod view;
pub mod workers;
pub mod world_rituals;
pub mod world_spells;

/// Debug tracing: `FFH_AI_TRACE=all` or `FFH_AI_TRACE=<player id>` prints AI decisions to
/// stderr. Read once; it only prints, so it cannot change the game.
pub fn trace_on(p: PlayerId) -> bool {
    static TRACE: std::sync::OnceLock<Option<i32>> = std::sync::OnceLock::new();
    let t = TRACE.get_or_init(|| match std::env::var("FFH_AI_TRACE") {
        Ok(v) if v == "all" => Some(-1),
        Ok(v) => v.parse().ok(),
        Err(_) => None,
    });
    matches!(*t, Some(-1)) || *t == Some(p.0 as i32)
}

#[macro_export]
macro_rules! trace {
    ($g:expr, $p:expr, $($arg:tt)*) => {
        if $crate::trace_on($p) {
            eprintln!("[t{} p{}] {}", $g.game_turn(), $p.0, format!($($arg)*));
        }
    };
}

/// The AI controller. One instance may serve any number of players.
#[derive(Default)]
pub struct Ai {
    pub(crate) sites: Mutex<sites::SiteCaches>,
    /// Game turn of each player's last full `play_turn` (C++ calls `AI_unitUpdate` on every
    /// `update` until the turn ends; empire-level decisions are made once per turn). Only a
    /// shortcut: `play_turn` also derives "already played" from the game state.
    played: Mutex<std::collections::BTreeMap<PlayerId, i32>>,
    /// Each player's battle forecasts of its turn (`forecast::Cache`), lent to its view while it
    /// plays.
    forecasts: Mutex<std::collections::BTreeMap<PlayerId, forecast::Cache>>,
    /// Each player's route offers per city for the turn (`caravans::Memo`: saves path searches,
    /// changes no decision).
    pub(crate) caravans: Mutex<caravans::Memo>,
}

impl Ai {
    pub fn new() -> Ai {
        Ai::default()
    }

    /// Is this the first `play_turn` of player `p`'s turn (and the next one not)? The empire
    /// decisions are made on it, and a Host's state moves. A controller that did not see the earlier
    /// calls (a game saved mid-turn, resumed with a fresh AI) recognises them from the game state: the
    /// rules call again within a turn only while some unit is still moving, i.e. has spent moves this
    /// turn (`units::spent_moves`: a unit that began the turn a move short has not).
    fn first_call(&self, g: &Game, p: PlayerId) -> bool {
        let turn = g.game_turn();
        let seen = self.played.lock().unwrap().insert(p, turn) == Some(turn);
        !seen && !g.players[p].units.iter().any(|&u| g.units.contains(u) && units::spent_moves(g, u))
    }

    /// Player `p`'s forecast cache for this game turn (`forecast::Cache`), to lend to its view.
    fn lend_forecasts(&self, g: &Game, p: PlayerId) -> forecast::Cache {
        self.forecasts.lock().unwrap().remove(&p).unwrap_or_default().for_turn(g.game_turn())
    }

    /// The cache back from the view `v`; with telemetry on, the forecasts asked for and played
    /// on this call reported (`decisions.forecast`).
    fn return_forecasts(&self, g: &Game, v: &mut view::View) {
        let c = std::mem::take(&mut v.forecasts);
        if g.telemetry.on() && c.calls.get() > 0 {
            g.tel_decision(v.p, "forecast", "calls", "", c.calls.get(), String::new);
            g.tel_decision(v.p, "forecast", "played", "", c.played.get(), String::new);
        }
        c.calls.set(0);
        c.played.set(0);
        self.forecasts.lock().unwrap().insert(v.p, c);
    }
}

pub fn ai_controller() -> ControllerRef {
    Arc::new(Ai::new())
}

impl Controller for Ai {
    fn name(&self) -> &str {
        "ffh-ai"
    }

    fn play_turn(&self, g: &mut Game, p: PlayerId) {
        if !g.players[p].alive {
            return;
        }
        let first_call = self.first_call(g, p);
        // A crusade Host (docs/CRUSADE.md) plays only its war.
        // So does the host of a horde.
        if g.player_is_crusade_host(p) {
            if g.horde_of_host(p).is_some() {
                horde::host_turn(g, p, first_call);
            } else {
                crusade::host_turn(g, p, first_call);
            }
            squads::turn(g, p);
            return;
        }
        if first_call {
            armies::from_garrisons(g, p); // the field stacks in our cities are armies again
            ext::start_turn(g, p); // units take the Khazad's tunnels before they play
            vassals::demand(g, p); // the capitulations due (docs/VASSALS.md, section 7)
        }
        // The first call's empire decisions read only the view's header (diplomacy, offers, the
        // exposure diagnostic), and the view is rebuilt after them: analyse it now only when the
        // units play on it (a later call, or the barbarians).
        let mut v = view::View::header(g, p);
        v.forecasts = self.lend_forecasts(g, p);
        if !first_call || v.barbarian {
            v.analyze(g);
        }
        if first_call && !v.barbarian {
            military::report_exposure(g, &v, p);
        }
        if !first_call {
            // Called again in the same turn: only groups that still need orders.
            units::play(self, g, &mut v);
            self.return_forecasts(g, &mut v);
            return;
        }
        if !v.barbarian {
            if trace_on(p) {
                trace!(g, p, "{}", victory::describe(g, p, &victory::plan(g, p)));
                if g.armageddon_began() {
                    trace!(g, p, "{}", ending::describe(g, p));
                }
            }
            if g.telemetry.on() {
                telemetry_intents(g, p);
            }
            grand_plan::review(self, g, p); // the route and the step the turn works toward
            ending::raze_own(g, p);
            empire::manage(g, p);
            production::emergency(self, g, p);
            production::trouble_rebuild(self, g, p);
            production::wonder_emphasis(g, p);
            expansion::drop_settlers_without_a_site(self, g, p);
            expansion::prepare_escorts(self, g, p); // early-expansion
            diplomacy::reconsider_deals(g, p);
            diplomacy::manage(g, &v);
            // Capitulated into a puppet of its civilization (docs/VASSALS.md, 5.4): gone.
            if !g.players[p].alive {
                return;
            }
            offers::to_humans(g, &v); // ai-offers: deals offered to human players
            // Crusades and loans (docs/CRUSADE.md): pledged units leave before ours move.
            crusade::deliver(g, p);
            crusade::ask_for_loans(g, p);
            // A vassal of our own cities when our best plan does without them (city_plans.rs).
            vassals::form_own(g, p);
            // War declarations (and cities given to a vassal) change the picture.
            // (`View::new`, the forecast cache carried over.)
            let forecasts = std::mem::take(&mut v.forecasts);
            v = view::View::header(g, p);
            v.forecasts = forecasts;
            v.analyze(g);
            vassals::direct_vassals(g, p, military::war_target(g, &v));
            ext::empire_turn(self, g, &mut v); // civ-mechanics, trait-play
            governor::turn(self, g, p); // governed cities: priorities, empire orders (docs/GOVERNORS.md)
            armies::prepare(g, p); // garrisons, main army target size, commissions (docs/ARMIES.md)
            ext::content_turn(self, g, &mut v); // the cards, the world ritual, the Lanun's storm and the Khazad's tunnels (docs/CARDS.md)
            outposts::turn(g, p); // outposts raised to cities (docs/NAVAL.md, 9.2)
            caravans::turn(self, g, p); // a Caravan for a trade route (docs/TRADE.md, section 8)
        }
        if !v.barbarian {
            campaign::plan(g, &mut v);
            military_alloc::plan(g, &mut v);
            casting::barrage(g, &v);
        }
        squads::turn(g, p); // squads of one sorted before the turn's attacks (docs/ENGAGEMENTS.md)
        units::play(self, g, &mut v);
        if !v.barbarian {
            armies::reinforce(g, p, &v.campaign.marching()); // muster stationary main army and place remaining empire orders
            armies::to_garrisons(g, p); // the stacks in our cities defend them in shared squads until the next turn
        }
        squads::turn(g, p); // and for the battles it defends
        if !v.barbarian {
            units::cage_beasts(g, &v); // idle animals into the cities' cages, before any of them casts
        }
        ext::end_turn(g, p, v.barbarian); // content that acts once the units have moved; Break ice near our cities
        casting::end_turn(g, &v);
        // Spells may have summoned units or used moves: make sure nothing is left ready.
        units::finalize(g, p);
        self.return_forecasts(g, &mut v);
    }

    fn choose_production(&self, g: &mut Game, c: CityId) {
        // A crusade Host has no economy: its cities build nothing.
        if g.player_is_crusade_host(g.cities[c].owner) {
            return;
        }
        production::choose(self, g, c);
    }

    /// Who runs the AI's cities (docs/GOVERNORS.md): governors unless its government is
    /// Despotism or God King (`governor::choose_governance`).
    fn choose_city_governance(&self, g: &mut Game, p: PlayerId) {
        governor::choose_governance(g, p);
    }

    fn govern_gained_city(&self, g: &Game, c: CityId) -> bool {
        governor::wants_governors(g, g.cities[c].owner)
    }

    fn choose_research(&self, g: &Game, p: PlayerId) -> Option<TechType> {
        research::choose(g, p)
    }

    fn raze_conquered_city(&self, g: &Game, p: PlayerId, c: CityId) -> bool {
        diplomacy::raze_conquered_city(g, p, c)
    }

    /// Give a conquered city to a vassal of its civilization, or form one of it (docs/VASSALS.md,
    /// section 5), when [`vassals::capture_choice`]
    /// fires; else as before: raze when [`diplomacy::raze_conquered_city`] says so (for an AI the
    /// rules ask that after the losses), keep.
    fn conquered_city_choice(&self, g: &Game, p: PlayerId, c: CityId, q: &ffh_core::controller::ConqueredCityQuestion) -> ffh_core::controller::ConqueredCityChoice {
        use ffh_core::controller::ConqueredCityChoice;
        if let Some(choice) = vassals::capture_choice(g, p, c, q, !g.players[p].human) {
            return choice;
        }
        if q.can_raze && g.players[p].human && diplomacy::raze_conquered_city(g, p, c) {
            ConqueredCityChoice::Raze
        } else {
            ConqueredCityChoice::Keep
        }
    }

    fn consider_offer(&self, g: &Game, p: PlayerId, from: PlayerId, they_give: &[TradeData], we_give: &[TradeData]) -> bool {
        diplomacy::consider_offer(g, p, from, they_give, we_give)
    }

    fn judge_offer(&self, g: &Game, p: PlayerId, from: PlayerId, they_give: &[TradeData], we_give: &[TradeData]) -> OfferVerdict {
        diplomacy::judge_offer(g, p, from, they_give, we_give, false)
    }

    fn trade_value(&self, g: &Game, p: PlayerId, other: PlayerId, item: &TradeData, p_gets: bool) -> Option<i32> {
        trade::item_value(g, p, other, item, p_gets)
    }

    fn trade_refusal(&self, g: &Game, p: PlayerId, other: PlayerId, item: &TradeData) -> Option<String> {
        // Gold, all of it below our floor: none is for sale.
        if item.item_type == TradeableItem::TRADE_GOLD {
            return (g.players[p].gold > 0 && trade::gold_give_cost(g, p, 1).is_none()).then(|| trade::GOLD_KEPT.to_string());
        }
        match prices::give_price(g, p, other, item)? {
            Err(why) => Some(why.to_string()),
            Ok(_) => None,
        }
    }

    fn trade_note(&self, g: &Game, p: PlayerId, other: PlayerId, item: &TradeData, p_gets: bool) -> Option<String> {
        if item.item_type == TradeableItem::TRADE_MAPS {
            let (from, to) = if p_gets { (other, p) } else { (p, other) };
            return Some(prices::map_note(g, g.players[from].team, g.players[to].team));
        }
        if p_gets {
            return None;
        }
        if item.item_type == TradeableItem::TRADE_GOLD {
            return trade::gold_give_note(g, p, other, item.data);
        }
        prices::give_note(g, p, other, item)
    }

    fn attitude(&self, g: &Game, p: PlayerId, towards: PlayerId) -> AttitudeType {
        diplomacy::attitude(g, p, towards)
    }

    fn update_automated_group(&self, g: &mut Game, grp: GroupId) -> bool { automation::update(self, g, grp) }

    fn choose_event(&self, g: &Game, p: PlayerId, t: &EventTriggeredData, options: &[EventType]) -> Option<EventType> {
        events::choose(g, p, t, options)
    }

    fn choose_election(&self, g: &Game, p: PlayerId, vs: &VoteSelectionData) -> Option<usize> {
        council::choose_election(g, p, vs)
    }

    fn diplo_vote(&self, g: &Game, p: PlayerId, vote: &VoteSelectionSubData, source: VoteSourceType) -> PlayerVote {
        council::diplo_vote(g, p, vote, source)
    }

    fn crusade_pledge(&self, g: &Game, p: PlayerId, c: ffh_core::crusade::CrusadeId) -> Option<ffh_core::crusade::Pledge> {
        crusade::pledge(g, p, c)
    }

    fn crusade_draft_pick(&self, g: &Game, p: PlayerId, _c: ffh_core::crusade::CrusadeId, budget: i32, offered: &[(CityId, i32)]) -> Option<CityId> {
        crusade::draft_pick(g, p, budget, offered)
    }

    fn consider_loan(&self, g: &Game, p: PlayerId, proposal: &ffh_core::crusade::loan::LoanProposal) -> ffh_core::crusade::loan::LoanAnswer {
        crusade::consider_loan(g, p, proposal)
    }

    fn choose_loan_units(&self, g: &Game, p: PlayerId, terms: &ffh_core::crusade::loan::LoanTerms) -> Vec<UnitId> {
        crusade::pick_units(g, p, terms.strength as i64)
    }

    fn choose_lair_outcome(&self, g: &Game, _p: PlayerId, u: UnitId, _tier: ffh_core::ffh::lairs::LairTier, options: &[ffh_core::ffh::lairs::LairOutcome]) -> usize {
        use ffh_core::ffh::lairs::LairOutcome;
        // A simple preference for smaller threats and lasting rewards; the two offers are
        // already rolled, so choosing consumes no randomness and cannot redraw the category.
        let value = |outcome: &LairOutcome| match *outcome {
            LairOutcome::Monster { monster, henchman, count, .. } => -(g.d.units[monster].attack_rating() * 10 + g.d.units[henchman].attack_rating() * count * 3),
            LairOutcome::Result(key) => match key {
                "DEATH" => -10_000,
                "DEMONIC_POSSESSION" | "CAGE" => -900,
                "PLAGUED" | "WITHERED" | "DISEASED" => -600,
                "COLLAPSE" => -100 - g.units[u].damage,
                "POISONED" | "RUSTED" | "ENRAGED" | "CRAZED" => -200,
                k if k.starts_with("SPAWN_") => -300,
                "NOTHING" => 0,
                "TECH" | "GOLDEN_AGE" => 500,
                k if k.starts_with("PRISONER_") || k.starts_with("BONUS_") => 400,
                "HIGH_GOLD" | "TREASURE_VAULT" => 300,
                _ => 100,
            },
        };
        options.iter().enumerate().max_by_key(|(i, o)| (value(o), std::cmp::Reverse(*i))).map_or(0, |(i, _)| i)
    }

    fn choose_free_promotion(&self, g: &Game, p: PlayerId, _u: UnitId, options: &[PromotionType]) -> Option<PromotionType> {
        ext::free_promotion(g, p, options)
    }

    /// This game's commissions (docs/MUSTER.md, section 8): a commissioned army's soldier takes
    /// the promotion the AI would pick for it.
    fn choose_promotion(&self, g: &Game, u: UnitId) -> Option<PromotionType> {
        units::best_promotion(g, u)
    }

    /// A city's permanent perk (docs/SPECIALTIES.md).
    fn choose_specialty(&self, g: &Game, c: CityId) -> Option<usize> {
        specialty::choose(g, c)
    }

    fn choose_free_bonus(&self, g: &Game, p: PlayerId, _c: CityId, _b: BuildingType, options: &[BonusType]) -> Option<BonusType> {
        ext::free_bonus(g, p, options)
    }
}

/// The plans telemetry follows as they change (ffh_core::telemetry, docs/TELEMETRY.md): the victory
/// goal, the finances, the war being prepared.
fn telemetry_intents(g: &Game, p: PlayerId) {
    let plan = victory::plan_ours(g, p);
    g.tel_intent(p, "goal", || plan.goal().map_or_else(|| "none".to_string(), |goal| format!("{goal:?}")));
    g.tel_intent(p, "route", || grand_plan::route_name(grand_plan::route(g, p)).to_string());
    g.tel_intent(p, "step", || grand_plan::step_name(grand_plan::step(g, p)).to_string());
    let f = finance::state(g, p);
    let finance = if f.structural() {
        "structural_deficit"
    } else if f.support_heavy() {
        "support_heavy"
    } else if f.rate < 0 {
        "losing_gold"
    } else {
        "ok"
    };
    g.tel_intent(p, "finance", || finance.to_string());
    let team = g.players[p].team;
    g.tel_intent(p, "war_prep", || diplomacy::preparing_target(g, team).map_or_else(|| "none".to_string(), |t| format!("team {}", t.0)));
    ext::intents(g, p);
}

#[cfg(test)]
mod tests {
    use super::*;
    use ffh_core::structs::{AreaEffect, AreaEffectKind};

    /// A unit that begins its turn a move short, under a Blizzard or in an enemy's Forest Paths, has
    /// not moved: the turn's first call is still the first, the second is not, and a fresh controller
    /// reads a unit that did move as a turn under way.
    #[test]
    fn a_unit_slowed_at_turn_start_hides_no_first_call() {
        let (us, them) = (PlayerId(0), PlayerId(1));
        for forest in [false, true] {
            let mut g = testkit::one_landmass_game(25);
            g.player_init_city(us, 4, 5, true, true);
            g.player_init_city(them, 15, 5, true, true);
            let rider = g.player_init_unit(us, g.d.t("UNIT_HORSEMAN"), 9, 5, Some(UnitAIType::UNITAI_ATTACK), None);
            let at = g.unit_plot(rider);
            if forest {
                let (t0, t1) = (g.players[us].team, g.players[them].team);
                g.team_meet(t0, t1, false);
                g.team_declare_war(t0, t1, false, None);
                g.team_set_has_tech(t1, g.d.t("TECH_CARD_FOREST_PATHS"), true, Some(them), false, false);
                g.plot_set_feature_type(at, Some(g.d.t("FEATURE_FOREST")));
                g.map.plots[at].owner = Some(them);
            } else {
                let until = g.game_turn() + 3;
                g.area_effects.push(AreaEffect { kind: AreaEffectKind::Blizzard, owner: them, plot: at, radius: 1, until, moved: -1 });
            }
            g.unit_do_turn(rider);
            assert!(g.unit_has_moved(rider) && !units::spent_moves(&g, rider), "a move short");
            let ai = Ai::new();
            assert!(ai.first_call(&g, us), "forest: {forest}");
            assert!(!ai.first_call(&g, us), "called again");
            g.units[rider].moves += g.d.defines.move_denominator;
            assert!(!Ai::new().first_call(&g, us), "resumed after it moved");
        }
    }
}
