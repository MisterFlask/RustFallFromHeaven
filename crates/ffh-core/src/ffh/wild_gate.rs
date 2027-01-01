//! The Sheaim's wild gates (docs/PORTING.md, "Changes from FFH2"): Planar Gates outside their
//! cities. One opens at the site of a seal that a Sheaim unit breaks ([`WildGateKind::Seal`]), and
//! one in the Ashen Veil city that Worldbreak names ([`WildGateKind::Cult`],
//! `ffh::world_ritual_spells::sheaim`).
//!
//! A wild gate charges like the gates in the Sheaim's cities ([`Game::planar_gate_rate`]) and calls a
//! Chaos Marauder each time, or a squad of five Minotaurs at once when Armageddon has begun
//! ([`Game::wild_gate_squad`]), for the charge of one creature. It supports its own few creatures,
//! which count toward no other gate's limit, and calls once a turn at most, when it has room for all it
//! calls: without room, or while its owner may not enter the land around it, it stores the charge of as
//! many calls as it supports (one, once Armageddon has begun). A
//! seal's gate closes when a combat unit of another team stands on it alone at the end of a turn; a
//! cult's when its city is gone or has lost the Ashen Veil. Nothing here draws a random number.

use ffh_data::*;

use crate::game::Game;
use crate::ids::*;
use crate::log::{Audience, LogMark};

use super::planar_gate::PLANAR_GATE_SUMMONS;

/// What a wild gate calls, and from the start of Armageddon on.
const CREATURE: &str = "UNIT_CHAOS_MARAUDER";
const ARMAGEDDON_CREATURE: &str = "UNIT_MINOTAUR";
/// The creatures a wild gate supports, and from the start of Armageddon on.
const LIMIT: i32 = 2;
const ARMAGEDDON_LIMIT: i32 = 7;
/// The creatures a wild gate calls at once from the start of Armageddon on: a full squad.
const ARMAGEDDON_SQUAD: i32 = 5;

/// Where a wild gate opened, which decides how it closes.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum WildGateKind {
    /// At the site of a broken seal.
    Seal,
    /// In a city with the Ashen Veil.
    Cult,
}

/// An open wild gate ([`Game::wild_gates`]).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WildGate {
    pub kind: WildGateKind,
    pub plot: PlotIdx,
    pub owner: PlayerId,
    pub charge: i32,
    /// Its living creatures.
    pub units: Vec<UnitId>,
}

impl Game {
    /// The wild gate on `plot`, by its index.
    pub fn wild_gate_at(&self, plot: PlotIdx) -> Option<usize> {
        self.wild_gates.iter().position(|w| w.plot == plot)
    }

    /// What wild gates call now.
    pub fn wild_gate_creature(&self) -> UnitType {
        self.d.t::<UnitType>(if self.armageddon_began() { ARMAGEDDON_CREATURE } else { CREATURE })
    }

    /// The living creatures each wild gate supports.
    pub fn wild_gate_limit(&self) -> i32 {
        if self.armageddon_began() { ARMAGEDDON_LIMIT } else { LIMIT }
    }

    /// The creatures a wild gate calls at once.
    pub fn wild_gate_squad(&self) -> i32 {
        if self.armageddon_began() { ARMAGEDDON_SQUAD } else { 1 }
    }

    /// Has wild gate `i` room for all it calls at once?
    pub fn wild_gate_has_room(&self, i: usize) -> bool {
        self.wild_gates[i].units.len() as i32 + self.wild_gate_squad() <= self.wild_gate_limit()
    }

    /// Turns until wild gate `i` holds the charge of its next call.
    pub fn wild_gate_turns(&self, i: usize) -> i32 {
        let rate = self.planar_gate_rate(self.wild_gates[i].owner).max(1);
        ((self.d.units[self.wild_gate_creature()].gate_charge - self.wild_gates[i].charge + rate - 1) / rate).max(1)
    }

    /// Player `p`'s creatures of the wild gates that are of a kind its city gates call: these do not
    /// count toward the city gates' limit.
    pub(crate) fn player_wild_gate_creatures(&self, p: PlayerId) -> i32 {
        let of_a_gate = |u: &UnitId| {
            let class = self.d.units[self.units[*u].unit_type].unit_class_type;
            PLANAR_GATE_SUMMONS.iter().any(|s| class == Some(self.d.t::<UnitClassType>(s.1)))
        };
        self.wild_gates.iter().filter(|w| w.owner == p).flat_map(|w| &w.units).filter(|&&u| self.units.contains(u) && !self.units[u].death_delay && of_a_gate(&u)).count() as i32
    }

    /// Opens a wild gate of player `p` on `plot`, which has none.
    pub(crate) fn open_wild_gate(&mut self, p: PlayerId, plot: PlotIdx, kind: WildGateKind) {
        if self.wild_gate_at(plot).is_some() {
            return;
        }
        self.wild_gates.push(WildGate { kind, plot, owner: p, charge: 0, units: Vec::new() });
        self.tell_of_wild_gate(plot, p, "opened");
    }

    fn tell_of_wild_gate(&mut self, plot: PlotIdx, owner: PlayerId, what: &str) {
        let (turn, d) = (self.game_turn(), self.d);
        let at = self.map.xy(plot);
        let place = self.map.plots[plot].plot_city.map(|c| d.text.name(&self.cities[c].name).to_string());
        let who = self.player_get_name(owner);
        let to = self.audience_revealed_plot(plot);
        self.log.msg_to_at(turn, to, at, LogMark::Event, || match place {
            Some(city) => format!("A wild gate of {who} {what} in {city}."),
            None => format!("A wild gate of {who} {what}."),
        });
    }

    /// Does wild gate `i` close now?
    fn wild_gate_closes(&self, i: usize) -> bool {
        let w = &self.wild_gates[i];
        match w.kind {
            WildGateKind::Cult => {
                let veil = self.d.t::<ReligionType>("RELIGION_THE_ASHEN_VEIL");
                !self.map.plots[w.plot].plot_city.is_some_and(|c| self.cities[c].has_religion[veil])
            }
            WildGateKind::Seal => {
                let team = self.players[w.owner].team;
                let (ours, theirs): (Vec<UnitId>, Vec<UnitId>) =
                    self.map.plots[w.plot].units.iter().copied().filter(|&u| self.unit_can_hold_site(u)).partition(|&u| self.unit_get_team(u) == team);
                ours.is_empty() && !theirs.is_empty()
            }
        }
    }

    /// Where a creature of wild gate `i` arrives: on the gate, or beside it when that is a city of
    /// another team or taken by its units. `None`: nowhere its owner may enter.
    pub fn wild_gate_exit(&self, i: usize) -> Option<PlotIdx> {
        let w = &self.wild_gates[i];
        let team = self.players[w.owner].team;
        let (x, y) = self.map.xy(w.plot);
        let beside = (0..DirectionType::NUM).filter_map(|k| self.plot_direction(x, y, DirectionType::from_usize(k)));
        std::iter::once(w.plot).chain(beside).find(|&q| {
            let plot = &self.map.plots[q];
            let open = plot.owner.is_none_or(|o| {
                let other = self.players[o].team;
                self.at_war(team, other) || self.team_is_open_borders(team, other) || self.team_is_friendly_territory(team, Some(other)) || self.team_is_barbarian(other)
            });
            open && !self.plot_is_water(q)
                && !self.plot_is_impassable(q)
                && plot.plot_city.is_none_or(|c| self.city_team(c) == team)
                && plot.units.iter().all(|&u| self.unit_get_team(u) == team)
        })
    }

    /// The end of a game turn for the wild gates: they close, or charge and call their creatures.
    pub(crate) fn wild_gates_do_turn(&mut self) {
        let mut i = 0;
        while i < self.wild_gates.len() {
            let (plot, p) = (self.wild_gates[i].plot, self.wild_gates[i].owner);
            if !self.players[p].alive {
                self.wild_gates.remove(i);
            } else if self.wild_gate_closes(i) {
                self.wild_gates.remove(i);
                self.tell_of_wild_gate(plot, p, "closed");
            } else {
                self.wild_gate_charges(i);
                i += 1;
            }
        }
    }

    fn wild_gate_charges(&mut self, i: usize) {
        let d = self.d;
        let (unit, squad) = (self.wild_gate_creature(), self.wild_gate_squad());
        let cost = d.units[unit].gate_charge;
        let charge = (self.wild_gates[i].charge + self.planar_gate_rate(self.wild_gates[i].owner)).min(cost * (self.wild_gate_limit() / squad));
        self.wild_gates[i].charge = charge;
        if charge < cost || !self.wild_gate_has_room(i) {
            return;
        }
        let Some(q) = self.wild_gate_exit(i) else { return };
        let p = self.wild_gates[i].owner;
        let (x, y) = self.map.xy(q);
        self.wild_gates[i].charge = charge - cost;
        for _ in 0..squad {
            let new = self.player_init_unit(p, unit, x, y, None, Some(DirectionType::DIRECTION_SOUTH));
            self.wild_gates[i].units.push(new);
        }
        let turn = self.game_turn();
        let name = d.text.name(&d.units[unit].base.description).to_string();
        self.log.msg_to_at(turn, Audience::Players(vec![p]), (x, y), LogMark::Event, || match squad {
            1 => format!("{name} arrived through a wild gate."),
            n => format!("{n} x {name} arrived through a wild gate."),
        });
    }

    /// `u` dies: its wild gate has room for another.
    pub(crate) fn wild_gate_unit_gone(&mut self, u: UnitId) {
        for w in self.wild_gates.iter_mut() {
            w.units.retain(|&x| x != u);
        }
    }

    /// Unit `new` takes the place of `old` (`unit_convert`): with the same owner it stays its gate's.
    pub(crate) fn wild_gate_unit_converted(&mut self, new: UnitId, old: UnitId) {
        if self.units[new].owner == self.units[old].owner {
            self.wild_gates.iter_mut().flat_map(|w| w.units.iter_mut()).filter(|x| **x == old).for_each(|x| *x = new);
        }
    }

    /// Wild gate `i`'s state, a line each.
    pub fn wild_gate_calc(&self, i: usize) -> Vec<String> {
        let d = self.d;
        let info = &d.units[self.wild_gate_creature()];
        let w = &self.wild_gates[i];
        let name = d.text.name(&info.base.description);
        let calls = match self.wild_gate_squad() {
            1 => name.to_string(),
            n => format!("{n} x {name}"),
        };
        vec![
            format!("Calls: {calls} ({} charge).", info.gate_charge),
            format!("Charge: {}, +{} per turn.", w.charge, self.planar_gate_rate(w.owner)),
            format!("Creatures: {} of {}.", w.units.len(), self.wild_gate_limit()),
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const US: PlayerId = PlayerId(0);
    const THEM: PlayerId = PlayerId(1);

    /// The Sheaim and the Bannor on a small map, and a free inland plot with free land around it.
    fn game() -> (Game, PlotIdx) {
        let d = ffh_data::global();
        let mut setup = crate::setup::GameSetup::standard(d, 2, "WORLDSIZE_SMALL", 7);
        for (p, civ, leader) in [(US, "CIVILIZATION_SHEAIM", "LEADER_TEBRYN"), (THEM, "CIVILIZATION_BANNOR", "LEADER_CAPRIA")] {
            setup.players[p.0 as usize].civ = Some(d.t::<CivilizationType>(civ));
            setup.players[p.0 as usize].leader = Some(d.t::<LeaderHeadType>(leader));
        }
        let mut g = Game::new(d, setup);
        g.game_init();
        let free = |q: PlotIdx| !g.plot_is_water(q) && !g.plot_is_impassable(q) && g.map.plots[q].owner.is_none() && g.map.plots[q].units.is_empty();
        let site = g.map.plot_ids().find(|&q| {
            let (x, y) = g.map.xy(q);
            free(q) && (0..DirectionType::NUM).all(|k| g.plot_direction(x, y, DirectionType::from_usize(k)).is_some_and(free))
        });
        let site = site.expect("free land");
        // (Two armies far off keep both players alive.)
        for p in [US, THEM] {
            let q = g.map.plot_ids().find(|&q| q != site && !g.plot_is_water(q) && !g.plot_is_impassable(q) && g.map.plots[q].units.is_empty()).unwrap();
            add(&mut g, p, "UNIT_WARRIOR", q);
        }
        (g, site)
    }

    fn add(g: &mut Game, p: PlayerId, name: &str, q: PlotIdx) -> UnitId {
        let (x, y) = g.map.xy(q);
        g.player_init_unit(p, g.d.t::<UnitType>(name), x, y, None, None)
    }

    fn war(g: &mut Game) {
        let (a, b) = (g.players[US].team, g.players[THEM].team);
        g.team_meet(a, b, false);
        g.team_declare_war(a, b, false, None);
    }

    #[test]
    fn a_wild_gate_calls_up_to_its_own_limit_and_replaces_the_dead() {
        let (mut g, site) = game();
        g.open_wild_gate(US, site, WildGateKind::Seal);
        assert_eq!((g.wild_gate_turns(0), g.wild_gate_limit()), (9, 2));
        for turn in 1..=18 {
            assert_eq!(g.wild_gates[0].units.len(), (turn - 1) / 9);
            g.wild_gates_do_turn();
        }
        for _ in 0..40 {
            g.wild_gates_do_turn();
        }
        assert_eq!((g.wild_gates[0].units.len(), g.wild_gates[0].charge), (2, 180));
        // They fill no city gate's limit.
        assert_eq!(g.player_gate_creatures(US), 0);
        let u = g.wild_gates[0].units[0];
        assert_eq!(g.unit_plot(u), site);
        g.unit_kill(u, false, None);
        assert_eq!(g.wild_gates[0].units.len(), 1);
        g.wild_gates_do_turn();
        assert_eq!((g.wild_gates[0].units.len(), g.wild_gates[0].charge), (2, 90));
    }

    #[test]
    fn a_seals_gate_closes_under_another_teams_unit_alone_on_it() {
        let (mut g, site) = game();
        war(&mut g);
        g.open_wild_gate(US, site, WildGateKind::Seal);
        let ours = add(&mut g, US, "UNIT_WARRIOR", site);
        g.wild_gates_do_turn();
        assert_eq!(g.wild_gates.len(), 1);
        g.unit_kill(ours, false, None);
        add(&mut g, THEM, "UNIT_WARRIOR", site);
        g.wild_gates_do_turn();
        assert!(g.wild_gates.is_empty());
    }

    #[test]
    fn a_cults_gate_waits_for_a_way_in_and_closes_without_the_veil() {
        let (mut g, site) = game();
        let (x, y) = g.map.xy(site);
        let c = g.player_init_city(THEM, x, y, true, true);
        let veil = g.d.t::<ReligionType>("RELIGION_THE_ASHEN_VEIL");
        g.city_set_has_religion(c, veil, true, false, false);
        g.open_wild_gate(US, site, WildGateKind::Cult);
        for _ in 0..40 {
            g.wild_gates_do_turn();
        }
        assert_eq!((g.wild_gates[0].units.len(), g.wild_gates[0].charge), (0, 180), "at peace it only stores charge");
        war(&mut g);
        g.wild_gates_do_turn();
        g.wild_gates_do_turn();
        assert_eq!(g.wild_gates[0].units.len(), 2);
        for &u in &g.wild_gates[0].units {
            let (ux, uy) = g.map.xy(g.unit_plot(u));
            assert_eq!(g.plot_distance(x, y, ux, uy), 1);
        }
        g.city_set_has_religion(c, veil, false, false, false);
        g.wild_gates_do_turn();
        assert!(g.wild_gates.is_empty());
    }

    #[test]
    fn armageddon_brings_squads_of_minotaurs() {
        let (mut g, site) = game();
        g.open_wild_gate(US, site, WildGateKind::Seal);
        let before = g.planar_gate_rate(US);
        g.armageddon.began = Some(g.game_turn());
        assert_eq!((g.wild_gate_creature(), g.wild_gate_limit()), (g.d.t::<UnitType>("UNIT_MINOTAUR"), 7));
        assert_eq!(g.planar_gate_rate(US), before * 2);
        let calls = |g: &mut Game| {
            while g.wild_gate_turns(0) > 1 {
                g.wild_gates_do_turn();
            }
            let had = g.wild_gates[0].units.len();
            g.wild_gates_do_turn();
            (had, g.wild_gates[0].units.len())
        };
        assert_eq!(calls(&mut g), (0, 5), "a squad at once");
        // With room for less than a squad it stores the charge of a call.
        let lose = |g: &mut Game, n: usize| {
            for u in g.wild_gates[0].units[..n].to_vec() {
                g.unit_kill(u, false, None);
            }
        };
        lose(&mut g, 2);
        for _ in 0..60 {
            g.wild_gates_do_turn();
        }
        assert_eq!((g.wild_gates[0].units.len(), g.wild_gates[0].charge), (3, 360));
        lose(&mut g, 1);
        assert_eq!(calls(&mut g), (2, 7), "room for a squad again");
    }
}
