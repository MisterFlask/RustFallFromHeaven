//! Forced capitulation (docs/VASSALS.md, section 7; the owner, 2026-12-31): a civilization
//! that holds the capital an enemy had when their war began, long enough, may demand its
//! capitulation, and the demand cannot be refused.
//!
//! - **The war's capital** ([`WarCapital`], in the loser's `Team::war_capitals`) is the city the
//!   Palace stood in when the war of conquest began: the plot is recorded, so a Palace that moves
//!   (`player_find_new_capital`) changes nothing. Recorded at the declaration, and on the next
//!   turn for a team that had no capital then (or a save from before format 119). Forgotten at
//!   peace. A raid war has none: no city changes hands in it.
//! - **The hold** counts one turn at the start of each game turn in which a city of the enemy's
//!   bloc (itself and its vassals) stands there. While that city is invested
//!   (`Game::city_is_invested`) the count waits; once the bloc no longer holds it, it is 0 again.
//! - **It is long enough** at `CAPITULATION_HOLD_TURNS`, and `CAPITULATION_HOLD_TURNS_PER_CITY`
//!   more for each city the loser still has.
//! - **What bars it** ([`CapitulationBar`]): the rules of vassalage (Code of Laws, the option No
//!   Vassal States, a vassal takes none), the Always War and No Changing War or Peace options,
//!   the Armageddon Counter once it has reached 100, and a human loser against an AI.
//!
//! The demand itself is the capitulation item of a deal (`TRADE_SURRENDER`), which exists only
//! once it is due ([`Game::team_capitulation_due`]). There is no other capitulation.

use crate::game::Game;
use crate::ids::*;
use crate::log::{LogMark, LogTag};
use crate::structs::TradeData;
use ffh_data::*;

/// The capital a team had when its war with `enemy` began, and how long `enemy`'s bloc has held it.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct WarCapital {
    pub enemy: TeamId,
    pub plot: PlotIdx,
    /// Turns counted.
    pub held: i32,
    /// The enemy was told the hold is long enough.
    pub told: bool,
}

/// A team's [`WarCapital`]s, one an enemy at most, by enemy.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct WarCapitals(pub Vec<WarCapital>);

/// Why no hold makes a team capitulate to another.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum CapitulationBar {
    /// Not at war, or in a raid war.
    NoWar,
    /// The option No Vassal States.
    Off,
    /// An option keeps the two at war.
    WarOption,
    /// One of the two is a vassal, a crusade's Host or the barbarians.
    NotFree,
    /// The loser is human and the winner is not.
    Human,
    /// The Armageddon Counter has reached 100 (the owner, 2026-12-31): a civilization with a lifeboat
    /// ready is not made a vassal, whatever becomes of the last events or the counter after it.
    Armageddon,
    /// The winner lacks Code of Laws.
    Tech,
}

/// The hold of team `them`'s capital by team `us`'s bloc ([`Game::team_capital_hold`]).
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct CapitalHold {
    /// The war's capital.
    pub plot: PlotIdx,
    /// The city there, held by `us`'s bloc; `None`: not held.
    pub city: Option<CityId>,
    /// The count waits: the city is invested.
    pub paused: bool,
    pub turns: i32,
    pub need: i32,
}

impl Game {
    /// Teams `t` and `other` enter a war of conquest: each records its capital.
    pub(crate) fn capitulation_war_began(&mut self, t: TeamId, other: TeamId) {
        for (a, b) in [(t, other), (other, t)] {
            self.teams[a].war_capitals.0.retain(|w| w.enemy != b);
            self.capitulation_record(a, b);
        }
    }

    /// Teams `t` and `other` are at peace.
    pub(crate) fn capitulation_war_ended(&mut self, t: TeamId, other: TeamId) {
        self.teams[t].war_capitals.0.retain(|w| w.enemy != other);
        self.teams[other].war_capitals.0.retain(|w| w.enemy != t);
    }

    /// Records the capital team `t` has now for its war with `enemy`, unless one is recorded.
    fn capitulation_record(&mut self, t: TeamId, enemy: TeamId) {
        if self.team_is_barbarian(t) || self.team_is_barbarian(enemy) || self.team_war_capital(t, enemy).is_some() {
            return;
        }
        let leader = self.team_get_leader_id(t);
        let Some(city) = leader.and_then(|p| self.player_get_capital_city(p)) else { return };
        let entry = WarCapital { enemy, plot: self.city_plot(city), held: 0, told: false };
        let list = &mut self.teams[t].war_capitals.0;
        let at = list.partition_point(|w| w.enemy < enemy);
        list.insert(at, entry);
    }

    fn team_war_capital(&self, t: TeamId, enemy: TeamId) -> Option<&WarCapital> {
        self.teams[t].war_capitals.0.iter().find(|w| w.enemy == enemy)
    }

    /// The city on `plot`, when team `t` or a vassal of its holds it.
    fn bloc_city_at(&self, t: TeamId, plot: PlotIdx) -> Option<CityId> {
        self.map.plots[plot].plot_city.filter(|&c| {
            let owner = self.city_team(c);
            owner == t || self.teams[owner].vassal[t]
        })
    }

    /// The start of team `t`'s turn: the enemies' holds of its war capitals count on.
    pub(crate) fn team_count_capital_holds(&mut self, t: TeamId) {
        let enemies: Vec<TeamId> = self.civ_team_ids().filter(|&e| e != t && self.team_is_alive(e) && self.team_at_full_war(t, e)).collect();
        self.teams[t].war_capitals.0.retain(|w| enemies.contains(&w.enemy));
        for &e in &enemies {
            self.capitulation_record(t, e);
        }
        for i in 0..self.teams[t].war_capitals.0.len() {
            let w = self.teams[t].war_capitals.0[i];
            let (held, told) = match self.bloc_city_at(w.enemy, w.plot) {
                None => (0, false),
                Some(c) if self.city_is_invested(c) => (w.held, w.told),
                Some(_) => (w.held + 1, w.told),
            };
            self.teams[t].war_capitals.0[i].held = held;
            self.teams[t].war_capitals.0[i].told = told;
            if !told && self.team_capitulation_due(t, w.enemy) {
                self.teams[t].war_capitals.0[i].told = true;
                let (turn, at, name) = (self.game_turn(), self.map.xy(w.plot), self.raid_war_team_name(t));
                for p in self.player_ids() {
                    if self.players[p].team == w.enemy && self.players[p].alive {
                        self.log.msg_marked(turn, Some(p), at, LogMark::City, LogTag::None, || format!("You can now demand the capitulation of the {name}."));
                    }
                }
            }
        }
    }

    /// The hold of the capital team `them` had when its war with `us` began; `None` without such a
    /// war (or a capital).
    pub fn team_capital_hold(&self, them: TeamId, us: TeamId) -> Option<CapitalHold> {
        let w = self.team_war_capital(them, us)?;
        let city = self.bloc_city_at(us, w.plot);
        Some(CapitalHold {
            plot: w.plot,
            city,
            paused: city.is_some_and(|c| self.city_is_invested(c)),
            turns: if city.is_some() { w.held } else { 0 },
            need: self.team_capitulation_need(them),
        })
    }

    /// The turns team `them`'s capital must be held before it can be made to capitulate.
    pub fn team_capitulation_need(&self, them: TeamId) -> i32 {
        let d = &self.d.defines;
        d.capitulation_hold_turns + d.capitulation_hold_turns_per_city * self.teams[them].num_cities
    }

    /// [`Game::team_capitulation_need`]'s calculation: `Turns to hold: 5 + 4 cities × 1 = 9.`
    pub fn team_capitulation_need_calc(&self, them: TeamId) -> Vec<String> {
        let (d, n) = (&self.d.defines, self.teams[them].num_cities);
        let noun = if n == 1 { "city" } else { "cities" };
        vec![format!("Turns to hold: {} + {n} {noun} × {} = {}.", d.capitulation_hold_turns, d.capitulation_hold_turns_per_city, self.team_capitulation_need(them))]
    }

    /// Why `them` cannot be made to capitulate to `us`, whatever `us` holds; `None` when a hold can
    /// do it.
    pub fn team_capitulation_bar(&self, them: TeamId, us: TeamId) -> Option<CapitulationBar> {
        if them == us || !self.team_at_full_war(them, us) {
            Some(CapitulationBar::NoWar)
        } else {
            self.team_capitulation_bar_in_war(them, us)
        }
    }

    /// [`Game::team_capitulation_bar`] as it would be were the two in a war of conquest.
    pub fn team_capitulation_bar_in_war(&self, them: TeamId, us: TeamId) -> Option<CapitulationBar> {
        let free = |t: TeamId| self.team_is_alive(t) && !self.team_is_barbarian(t) && !self.team_is_crusade_host(t) && !self.team_is_a_vassal(t);
        if self.is_option(GameOptionType::GAMEOPTION_NO_VASSAL_STATES) {
            Some(CapitulationBar::Off)
        } else if self.options_bar_peace(us, them).is_some() || self.teams[us].permanent_war_peace[them] || self.teams[them].permanent_war_peace[us] {
            Some(CapitulationBar::WarOption)
        } else if !free(them) || !free(us) {
            Some(CapitulationBar::NotFree)
        } else if self.team_is_human(them) && !self.team_is_human(us) {
            Some(CapitulationBar::Human)
        } else if self.armageddon.reached || self.armageddon_began() {
            Some(CapitulationBar::Armageddon)
        } else if !self.team_is_vassal_state_trading(us) {
            Some(CapitulationBar::Tech)
        } else {
            None
        }
    }

    /// Must team `them` capitulate to `us` when asked?
    pub fn team_capitulation_due(&self, them: TeamId, us: TeamId) -> bool {
        self.team_capitulation_bar(them, us).is_none() && self.team_capital_hold(them, us).is_some_and(|h| h.city.is_some() && h.turns >= h.need)
    }

    /// Does an enemy hold the capital team `t` had when their war began? Then `t` becomes nobody
    /// else's vassal.
    pub fn team_capital_is_held(&self, t: TeamId) -> bool {
        self.teams[t].war_capitals.0.iter().any(|w| self.team_capitulation_bar(t, w.enemy).is_none() && self.bloc_city_at(w.enemy, w.plot).is_some())
    }

    /// Player `p` demands the capitulation of `other`: done when it is due
    /// ([`Game::team_capitulation_due`]); whether it was.
    pub fn player_demand_capitulation(&mut self, p: PlayerId, other: PlayerId) -> bool {
        if !self.team_capitulation_due(self.players[other].team, self.players[p].team) {
            return false;
        }
        let item: TradeData = crate::utils::set_trade_item(TradeableItem::TRADE_SURRENDER, 0);
        self.implement_deal(other, p, &[item], &[], false);
        true
    }
}
