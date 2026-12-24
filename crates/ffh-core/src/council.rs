//! The Council of Esus as a state religion (docs/PORTING.md, "Changes from FFH2"), hung on the
//! religion's flags rather than its name:
//!
//! - **Deniable raids** (`ReligionInfo::deniable_raids`): a raid war its followers declare without
//!   a casus belli gives the raided side none, brings in none of its defensive-pact partners and
//!   costs the raiders none of their own pacts (default).
//! - **Betrayal** (`ReligionInfo::betrayal`): the first battle a follower fights at a city of
//!   another team that has the religion, in a war of conquest, makes half the city's guards
//!   (rounded down) desert: they are gone before the battle. The religion must have been in the
//!   city for `BETRAYAL_TURNS`, and as long must pass before the city's guards desert again
//!   (default). The guards that muster afterwards replace them.
//! - **Its price**: spreading the religion to a foreign city costs `BETRAYAL_SPREAD_COST` gold
//!   more for each other foreign city that has it.
//! - **Sight** (`ReligionInfo::update_sight`): every follower sees around every city that has it
//!   (`plot_update_sight`).

use ffh_data::*;

use crate::engagement::WarTest;
use crate::game::Game;
use crate::ids::*;

/// The game turn from which a city's guards desert ([`crate::city::City::betrayal_turn`]).
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub struct BetrayalTurn(pub i32);

impl Game {
    /// Whether a player of team `t` has `religion` as its state religion.
    pub fn team_follows_religion(&self, t: TeamId, religion: ReligionType) -> bool {
        self.player_ids().any(|p| self.players[p].team == t && self.player_get_state_religion(p) == Some(religion))
    }

    /// Whether a raid war declared by team `t` on `other` now would be deniable (module comment).
    pub fn team_raid_is_deniable(&self, t: TeamId, other: TeamId) -> bool {
        !self.team_is_barbarian(t)
            && !self.team_is_barbarian(other)
            && self.team_casus_belli(t, other).is_none()
            && self.d.religions.keys().any(|r| self.d.religions[r].deniable_raids && self.team_follows_religion(t, r))
    }

    /// The religion that makes the guards of cities desert to player `p`: its state religion.
    pub fn player_betrayal_religion(&self, p: PlayerId) -> Option<ReligionType> {
        self.player_get_state_religion(p).filter(|&r| self.d.religions[r].betrayal)
    }

    /// The turn from which city `c`'s guards desert when player `p` attacks it in a war of
    /// conquest; `None`: never (no such religion in the city, or a city of its own team).
    pub fn city_betrayal_turn(&self, c: CityId, p: PlayerId) -> Option<i32> {
        let r = self.player_betrayal_religion(p)?;
        (self.city_team(c) != self.players[p].team && self.cities[c].has_religion[r]).then(|| self.cities[c].betrayal_turn.0)
    }

    /// The guards of city `c` that desert when player `p` attacks it now, under `war`: the last
    /// half of them in plot order, rounded down.
    pub fn city_deserters(&self, c: CityId, p: PlayerId, war: WarTest) -> Vec<UnitId> {
        if !self.city_betrayal_turn(c, p).is_some_and(|t| self.game_turn() >= t) {
            return Vec::new();
        }
        let (us, them) = (self.players[p].team, self.city_team(c));
        // (A declaration of war on a raided team makes the raid war a war of conquest.)
        let at_war = self.team_at_full_war(us, them) || self.engage_declared(us, war).is_some_and(|w| w[them]);
        if !at_war {
            return Vec::new();
        }
        let guards = self.city_guard_units(c);
        guards[guards.len() - guards.len() / 2..].to_vec()
    }

    /// The deserters of city `c` leave as player `p`'s battle there begins.
    pub(crate) fn city_betray(&mut self, c: CityId, p: PlayerId) {
        let gone = self.city_deserters(c, p, WarTest::AtWar);
        if gone.is_empty() {
            return;
        }
        let n = gone.len();
        for u in gone {
            self.unit_remove_quietly(u);
        }
        self.cities[c].betrayal_turn = BetrayalTurn(self.game_turn() + self.d.defines.betrayal_turns);
        let (us, them) = (self.players[p].team, self.city_team(c));
        let to = self.audience_where(|q| self.players[q].team == us || self.players[q].team == them);
        let turn = self.game_turn();
        let city = self.cities[c].name.clone();
        let religion = self.player_betrayal_religion(p).map_or(String::new(), |r| self.d.text.name(&self.d.religions[r].base.description).to_string());
        self.log.msg_to(turn, to, || format!("{city}: {n} guard{} desert{} ({religion}).", if n == 1 { "" } else { "s" }, if n == 1 { "s" } else { "" }));
    }

    /// What casting `spell` costs unit `u`'s owner in gold where it stands:
    /// [`Game::player_spell_gold_cost`], and for a spell that spreads a religion of betrayal to a
    /// foreign city, `BETRAYAL_SPREAD_COST` for each other foreign city that has it.
    pub fn unit_spell_gold_cost(&self, u: UnitId, spell: SpellType) -> i32 {
        let owner = self.units[u].owner;
        let cost = self.player_spell_gold_cost(owner, spell);
        let Some(r) = self.d.spells[spell].spread_religion.filter(|&r| self.d.religions[r].betrayal) else { return cost };
        let team = self.players[owner].team;
        let foreign = |c: CityId| self.city_team(c) != team;
        let Some(here) = self.unit_plot_opt(u).and_then(|p| self.map.plots[p].plot_city).filter(|&c| self.cities.contains(c) && foreign(c)) else {
            return cost;
        };
        // (Not counting the city itself: the price is taken after the spread.)
        let held = self.cities.ids().into_iter().filter(|&c| c != here && foreign(c) && self.cities[c].has_religion[r]).count() as i32;
        cost + held * self.d.defines.betrayal_spread_cost
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::casus_belli::{CasusBelliCause, WarStanding};
    use crate::map::{Map, MapInitData};
    use crate::raid_war::RaidSide;
    use crate::setup::GameSetup;

    /// Players 0 and 1 a plot apart: player 1's city with its five guards, player 0's units beside
    /// it. Player 0 follows the Council, which came to the city `turns` ago.
    fn world(turns: i32) -> (Game, CityId, PlotIdx, ReligionType) {
        let d = ffh_data::global();
        let mut setup = GameSetup::standard(d, 3, "WORLDSIZE_SMALL", 5);
        setup.options[GameOptionType::GAMEOPTION_NO_BARBARIANS] = true;
        let mut g = Game::new(d, setup);
        g.game_init();
        for u in g.units.ids() {
            g.unit_remove_quietly(u);
        }
        let (np, nt) = (g.num_players(), g.num_teams());
        g.map = Map::new(d, &MapInitData { grid_w: 40, grid_h: 12, ..Default::default() }, np, nt);
        for q in g.map.plot_ids() {
            g.plot_set_plot_type(q, PlotType::PLOT_LAND, false);
            g.plot_set_terrain_type(q, d.t("TERRAIN_GRASS"), false);
        }
        g.map_recalculate_areas();
        g.update_plot_groups();
        for (a, b) in [(0, 1), (0, 2), (1, 2)] {
            g.team_meet(TeamId(a), TeamId(b), false);
        }
        // Full squads: five guards to a city.
        for tech in ["TECH_WARFARE", "TECH_MILITARY_STRATEGY"] {
            g.team_set_has_tech(TeamId(1), d.t::<TechType>(tech), true, None, false, false);
        }
        let esus = d.t::<ReligionType>("RELIGION_COUNCIL_OF_ESUS");
        let (p0, p1) = (PlayerId(0), PlayerId(1));
        for p in [p0, p1] {
            let x = 2 + 24 * p.0 as i32;
            g.player_init_city(p, x, 7, true, true);
        }
        let c = g.player_init_city(p1, 12, 3, true, true);
        g.players[p0].state_religion_count = 1;
        g.player_set_last_state_religion(p0, Some(esus));
        g.city_set_has_religion(c, esus, true, false, false);
        g.cities[c].betrayal_turn.0 -= turns;
        let from = g.map.plot_xy(12, 4).unwrap();
        (g, c, from, esus)
    }

    fn defenders(g: &Game, c: CityId, war: WarTest) -> usize {
        g.engage_defenders(g.city_plot(c), PlayerId(0), &[], war).len()
    }

    #[test]
    fn half_the_guards_desert_once() {
        let (mut g, c, _, _) = world(10);
        let (t0, t1) = (g.players[PlayerId(0)].team, g.players[PlayerId(1)].team);
        assert_eq!(g.city_guard_units(c).len(), 5);
        assert_eq!(defenders(&g, c, WarTest::DeclareWar(t1)), 3, "the preview of a declaration counts them gone");
        g.team_declare_war(t0, t1, false, None);
        assert_eq!(defenders(&g, c, WarTest::AtWar), 3);
        assert_eq!(g.city_guard_units(c).len(), 5, "nobody has attacked");
        g.city_betray(c, PlayerId(0));
        assert_eq!(g.city_guard_units(c).len(), 3);
        assert_eq!(defenders(&g, c, WarTest::AtWar), 3, "not again before {} turns", g.d.defines.betrayal_turns);
        assert_eq!(g.cities[c].betrayal_turn.0, g.game_turn() + g.d.defines.betrayal_turns);
    }

    #[test]
    fn a_battle_makes_them_desert() {
        let (mut g, c, from, _) = world(10);
        let (t0, t1) = (g.players[PlayerId(0)].team, g.players[PlayerId(1)].team);
        g.team_declare_war(t0, t1, false, None);
        let (x, y) = g.map.xy(from);
        let u = g.player_init_unit(PlayerId(0), g.d.t("UNIT_WARRIOR"), x, y, None, None);
        let to = g.city_plot(c);
        let group = g.units[u].group;
        g.engage(crate::engagement::engage::EngageOrder { p: PlayerId(0), from, to, launcher: group, squad: None, forced: None, log: None, surprise: false }).unwrap();
        assert_eq!(g.cities[c].betrayal_turn.0, g.game_turn() + g.d.defines.betrayal_turns);
        assert!(g.city_guard_units(c).len() <= 3);
    }

    #[test]
    fn who_is_not_betrayed() {
        let (mut g, c, _, esus) = world(9);
        let (t0, t1) = (g.players[PlayerId(0)].team, g.players[PlayerId(1)].team);
        g.team_declare_war(t0, t1, false, None);
        assert_eq!(defenders(&g, c, WarTest::AtWar), 5, "a turn too soon");
        g.cities[c].betrayal_turn.0 -= 1;
        assert_eq!(defenders(&g, c, WarTest::AtWar), 3);
        assert!(g.city_deserters(c, PlayerId(2), WarTest::DeclareWar(t1)).is_empty(), "another religion");
        g.city_set_has_religion(c, esus, false, false, false);
        assert_eq!(defenders(&g, c, WarTest::AtWar), 5, "driven out of the city");
    }

    #[test]
    fn a_raid_is_deniable() {
        let (mut g, _, _, _) = world(0);
        let t = |p: u8| TeamId(p);
        let (us, victim, partner) = (t(0), t(1), t(2));
        for (a, b) in [(victim, partner), (partner, victim)] {
            g.teams[a].defensive_pact[b] = true;
        }
        let mut other = g.scratch_copy();
        g.team_declare_raid(us, victim, false);
        assert_eq!(g.team_raid_side(us, victim), RaidSide::Raider);
        assert_eq!(g.team_casus_belli(victim, us), None);
        assert!(!g.teams[partner].at_war[us]);
        assert_eq!(g.team_declare_war_standing(victim, us), WarStanding::Unprovoked);
        // Another religion's raid is no secret.
        other.player_set_last_state_religion(PlayerId(0), None);
        other.team_declare_raid(us, victim, false);
        assert_eq!(other.team_casus_belli(victim, us).map(|c| c.cause), Some(CasusBelliCause::Raided));
        assert!(other.teams[partner].at_war[us]);
    }

    #[test]
    fn the_price_rises_with_the_foreign_cities_that_have_it() {
        let (mut g, c, _, esus) = world(0);
        let spread = g.d.t::<SpellType>("SPELL_SPREAD_THE_COUNCIL_OF_ESUS");
        let u = g.player_init_unit(PlayerId(0), g.d.t("UNIT_NIGHTWATCH"), 2, 7, None, None);
        assert_eq!(g.unit_spell_gold_cost(u, spread), 25, "at home");
        let theirs = g.players[PlayerId(1)].cities.iter().copied().find(|&x| x != c).unwrap();
        let (x, y) = (g.cities[theirs].x, g.cities[theirs].y);
        g.unit_set_xy(u, x, y, false);
        assert_eq!(g.unit_spell_gold_cost(u, spread), 50, "one foreign city has it");
        g.city_set_has_religion(theirs, esus, true, false, false);
        assert_eq!(g.unit_spell_gold_cost(u, spread), 50, "the same once spread there");
        g.city_set_has_religion(c, esus, false, false, false);
        assert_eq!(g.unit_spell_gold_cost(u, spread), 25);
    }

    #[test]
    fn every_follower_sees_the_cities_that_have_it() {
        let (mut g, c, _, esus) = world(0);
        let (plot, t0, t2) = (g.city_plot(c), g.players[PlayerId(0)].team, g.players[PlayerId(2)].team);
        assert!(g.plot_is_visible(plot, t0) && !g.plot_is_visible(plot, t2));
        g.players[PlayerId(2)].state_religion_count = 1;
        g.player_set_last_state_religion(PlayerId(2), Some(esus));
        assert!(g.plot_is_visible(plot, t2));
        // A civic without a state religion ends it, and so does the end of the religion there.
        g.player_change_state_religion_count(PlayerId(2), -1);
        assert!(!g.plot_is_visible(plot, t2) && g.plot_is_visible(plot, t0));
        g.city_set_has_religion(c, esus, false, false, false);
        assert!(!g.plot_is_visible(plot, t0));
    }
}
