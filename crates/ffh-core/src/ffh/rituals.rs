//! Rituals (the owner's decision, 2026-11-12; docs/CARDS.md, "World rituals"; docs/PORTING.md,
//! "Changes from FFH2"): every project is a ritual, and so is a building whose completion makes its
//! city a lifeboat (the Tower of Mastery, the final Altar of the Luonnotar; the owner, 2026-12-27:
//! everyone sees one coming). Three rules hold for every ritual ([`Ritual`]):
//! - **seen by everyone** (2026-11-17): while it is its city's first build, the city's plot is
//!   visible to every living team ([`Game::sync_ritual_sight`], after every change to the head of
//!   a queue and once a game turn);
//! - **not delayed without loss**: a ritual with production that is not its city's first build
//!   (taken off the queue, or put behind another order) loses all its production in that city
//!   ([`Game::city_check_rituals`], after every change to the head of a queue); the empire
//!   orders do not go in front of one in progress;
//! - **not hurried with gold**: a hurry with a gold cost (`gold_per_production`) is refused while
//!   the city's first build is a ritual ([`Game::city_can_hurry`]). Hurrying with population and a
//!   great person's hurry are allowed (in FFH2 a project took neither).
//!
//! The start and the abandonment of a world ritual, of Ascension and of a lifeboat building are news
//! to every player ([`Game::ritual_is_announced`]); each says its own completion. The world rituals
//! (`world_rituals.rs`) have rules of their own on top (one per player, doubling cost, charge).

use crate::game::Game;
use crate::ids::*;
use crate::log::{LogMark, LogTag, RitualNews};
use ffh_data::*;

/// A ritual: what a city performs while it is its first build.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Ritual {
    Project(ProjectType),
    /// A building that makes its city a lifeboat (`BuildingInfo::lifeboat`).
    Building(BuildingType),
}

impl Game {
    /// Is `building` a ritual? One that makes its city a lifeboat is.
    pub fn building_is_ritual(&self, building: BuildingType) -> bool {
        self.d.buildings[building].lifeboat
    }

    /// Does completing `ritual` give a lifeboat: a lifeboat building, or the Raising of Carcosa?
    pub fn ritual_gives_a_lifeboat(&self, ritual: Ritual) -> bool {
        match ritual {
            Ritual::Project(p) => self.carcosa_ritual() == Some(p),
            Ritual::Building(b) => self.building_is_ritual(b),
        }
    }

    /// Is `ritual` one whose holder can win the Armageddon ending by completing it: Ascension, or one
    /// that gives a lifeboat?
    pub fn ritual_decides_the_ending(&self, ritual: Ritual) -> bool {
        matches!(ritual, Ritual::Project(p) if self.d.projects[p].base.type_ == "PROJECT_ASCENSION") || self.ritual_gives_a_lifeboat(ritual)
    }

    /// Are `ritual`'s start and abandonment news to every player?
    pub fn ritual_is_announced(&self, ritual: Ritual) -> bool {
        matches!(ritual, Ritual::Project(p) if self.d.projects[p].world_ritual) || self.ritual_decides_the_ending(ritual)
    }

    /// The production city `c` has put into `ritual`.
    pub fn city_ritual_progress(&self, c: CityId, ritual: Ritual) -> i32 {
        match ritual {
            Ritual::Project(p) => self.cities[c].project_production[p],
            Ritual::Building(b) => self.cities[c].building_production[b],
        }
    }

    /// The ritual at the head of city `c`'s queue that decides the ending ([`Game::ritual_decides_the_ending`]),
    /// once it has production in it (when everyone was told).
    pub fn city_ending_ritual(&self, c: CityId) -> Option<Ritual> {
        self.city_ritual_in_progress(c).filter(|&r| self.ritual_decides_the_ending(r))
    }

    /// `<Civilization> <verb> <ritual> in <city>.` to every living player, at the city's plot.
    pub(crate) fn ritual_news(&mut self, c: CityId, ritual: Ritual, news: RitualNews) {
        if !self.log.enabled {
            return;
        }
        let d = self.d;
        let p = self.cities[c].owner;
        let civ = crate::log::capital(&self.player_nation(p));
        let name = match ritual {
            Ritual::Project(p) => &d.projects[p].base.description,
            Ritual::Building(b) => &d.buildings[b].base.description,
        };
        let name = d.text.name(name).to_string();
        let city = d.text.name(&self.cities[c].name).to_string();
        let at = (self.cities[c].x, self.cities[c].y);
        let turn = self.game_turn();
        let verb = news.verb();
        for o in self.player_ids().collect::<Vec<_>>() {
            if self.players[o].alive && !self.player_is_barbarian(o) {
                // A player who has not met the ritual's owner is not told who it is.
                let met = self.teams[self.players[o].team].has_met[self.players[p].team];
                let who = if met { civ.as_str() } else { "Unknown civilization" };
                self.log.msg_marked(turn, Some(o), at, LogMark::Event, LogTag::Ritual(news), || format!("{who} {verb} {name} in {city}."));
            }
        }
    }

    /// Is `project` a ritual? Every project is.
    pub fn project_is_ritual(&self, _project: ProjectType) -> bool {
        true
    }

    /// Is `hurry` paid with gold (a gold cost per production)? Such a hurry does not hurry a
    /// ritual.
    pub fn hurry_is_gold(&self, hurry: HurryType) -> bool {
        self.d.hurries[hurry].gold_per_production > 0
    }

    /// The ritual at the head of city `c`'s queue, whatever its progress.
    pub fn city_head_ritual(&self, c: CityId) -> Option<Ritual> {
        let project = self.city_production_project(c).filter(|&p| self.project_is_ritual(p)).map(Ritual::Project);
        project.or_else(|| self.city_production_building(c).filter(|&b| self.building_is_ritual(b)).map(Ritual::Building))
    }

    /// The ritual city `c` is building: at the head of its queue with production put into it.
    /// Nothing goes in front of it without losing that production.
    pub fn city_ritual_in_progress(&self, c: CityId) -> Option<Ritual> {
        self.city_head_ritual(c).filter(|&r| self.city_ritual_progress(c, r) > 0)
    }

    /// After a change to city `c`'s queue: a ritual with production that is no longer first in it
    /// (taken off, or put behind another order) loses that production, and an announced
    /// one's loss is news to every player.
    pub fn city_check_rituals(&mut self, c: CityId) {
        let d = self.d;
        let head = self.city_head_ritual(c);
        let city = &self.cities[c];
        let projects = d.projects.keys().filter(|&p| city.project_production[p] > 0 && self.project_is_ritual(p)).map(Ritual::Project);
        let buildings = d.buildings.keys().filter(|&b| city.building_production[b] > 0 && self.building_is_ritual(b)).map(Ritual::Building);
        for ritual in projects.chain(buildings).filter(|&r| head != Some(r)).collect::<Vec<_>>() {
            match ritual {
                Ritual::Project(p) => self.cities[c].project_production[p] = 0,
                Ritual::Building(b) => self.cities[c].building_production[b] = 0,
            }
            if self.ritual_is_announced(ritual) {
                self.ritual_news(c, ritual, RitualNews::Abandoned);
            }
        }
    }

    /// After a change to city `c`'s queue head: [`Game::sync_ritual_sight`] if `c`'s plot is lit
    /// and its head is no ritual, or the other way round. Nothing to do otherwise (the common
    /// case: push and pop are frequent).
    pub fn city_sync_ritual_sight(&mut self, c: CityId) {
        let plot = self.city_plot(c);
        let lit = self.ritual_sight.binary_search_by_key(&plot, |e| e.0).is_ok();
        if lit != self.city_head_ritual(c).is_some() {
            self.sync_ritual_sight();
        }
    }

    /// The ritual's sight: the plot of every city whose first build is a ritual is
    /// visible to every living team, through the plots' visibility counts (+1 per team while it
    /// lasts; seeing it first reveals the plot and meets its owner, as any sight does).
    /// `Game::ritual_sight` lists the plots lit and, for each, the teams counted, so what is
    /// taken off always matches what was put on (teams born or dead since are put on or taken
    /// off here).
    pub fn sync_ritual_sight(&mut self) {
        let mut plots: Vec<PlotIdx> = self.cities.iter().filter(|&(c, _)| self.city_head_ritual(c).is_some()).map(|(c, _)| self.city_plot(c)).collect();
        plots.sort();
        plots.dedup();
        let teams: Vec<TeamId> = self.team_ids().filter(|&t| self.team_is_alive(t)).collect();
        let wanted: Vec<(PlotIdx, Vec<TeamId>)> = plots.into_iter().map(|p| (p, teams.clone())).collect();
        if wanted == self.ritual_sight {
            return;
        }
        // The new state first: a sight change below (meeting a team) never sees a stale list.
        let old = std::mem::replace(&mut self.ritual_sight, wanted.clone());
        let lit = |list: &[(PlotIdx, Vec<TeamId>)], p: PlotIdx| -> Vec<TeamId> { list.binary_search_by_key(&p, |e| e.0).map(|i| list[i].1.clone()).unwrap_or_default() };
        let mut changes: Vec<(PlotIdx, TeamId, i32)> = Vec::new();
        for (p, was) in &old {
            let now = lit(&wanted, *p);
            changes.extend(was.iter().filter(|t| !now.contains(t)).map(|&t| (*p, t, -1)));
        }
        for (p, now) in &wanted {
            let was = lit(&old, *p);
            changes.extend(now.iter().filter(|t| !was.contains(t)).map(|&t| (*p, t, 1)));
        }
        for (p, t, change) in changes {
            self.plot_change_visibility_count(p, t, change, None, true);
        }
    }

    /// Takes every ritual's sight off (before the teams' visibility counts are merged:
    /// `team_add_team`); [`Game::sync_ritual_sight`] puts it back.
    pub fn release_ritual_sight(&mut self) {
        for (p, teams) in std::mem::take(&mut self.ritual_sight) {
            for t in teams {
                self.plot_change_visibility_count(p, t, -1, None, true);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Ritual;
    use crate::game::Game;
    use crate::ids::*;
    use crate::setup::GameSetup;
    use ffh_data::*;

    const US: PlayerId = PlayerId(0);

    /// The Hippus (Warcry) with a city of size 8 holding Slavery's and a gold hurry, plenty of gold.
    fn game() -> (Game, CityId) {
        let d = ffh_data::global();
        let mut setup = GameSetup::standard(d, 2, "WORLDSIZE_DUEL", 7);
        for (slot, name) in ["CIVILIZATION_HIPPUS", "CIVILIZATION_BANNOR"].iter().enumerate() {
            let civ = d.t::<CivilizationType>(name);
            setup.players[slot].civ = Some(civ);
            setup.players[slot].leader = d.leader_heads.keys().find(|&l| d.civilizations[civ].leaders[l]);
        }
        let mut g = Game::new(d, setup);
        g.setup.options[GameOptionType::GAMEOPTION_NO_BARBARIANS] = true;
        g.game_init();
        let (x, y) = g.players[US].units.iter().map(|&u| (g.units[u].x, g.units[u].y)).next().expect("a unit");
        let c = g.player_init_city(US, x, y, true, true);
        g.city_set_population(c, 8);
        g.city_change_extra_happiness(c, 20);
        g.city_clear_order_queue(c);
        for h in ["HURRY_GOLD", "HURRY_POPULATION"] {
            g.players[US].hurry_count[d.t::<HurryType>(h)] += 1;
        }
        g.players[US].gold = 100_000;
        (g, c)
    }

    fn create(g: &mut Game, c: CityId, project: ProjectType) {
        g.city_push_order(c, OrderType::ORDER_CREATE, project.i(), -1, false, false, false, true);
        assert_eq!(g.city_head_ritual(c), Some(Ritual::Project(project)));
    }

    /// A ritual first in a city's queue makes the city's plot visible to every team: on while it
    /// is the head, off when it is popped, put behind another order or its city is destroyed;
    /// the counts come back to what they were.
    #[test]
    fn a_ritual_in_production_is_seen_by_every_team() {
        let (mut g, c) = game();
        let d = g.d;
        let project = d.t::<ProjectType>("PROJECT_RITES_OF_OGHMA");
        let warrior = d.t::<UnitType>("UNIT_WARRIOR");
        let plot = g.city_plot(c);
        let (us, them) = (g.players[US].team, g.players[PlayerId(1)].team);
        // Them: no sight of the city, whatever the map put near it.
        g.map.plots[plot].visibility_count[them] = 0;
        assert!(!g.plot_is_visible(plot, them));
        let count = |g: &Game, t: TeamId| g.map.plots[plot].visibility_count[t];
        let (ours, theirs) = (count(&g, us), count(&g, them));

        create(&mut g, c, project);
        assert!(g.plot_is_visible(plot, them), "seen by the other team");
        assert!(g.map.plots[plot].revealed[them]);
        assert_eq!((count(&g, us), count(&g, them)), (ours + 1, theirs + 1));
        // Appended behind it: still the head, nothing changes.
        g.city_push_order(c, OrderType::ORDER_TRAIN, warrior.i(), -1, false, false, true, false);
        assert_eq!((count(&g, us), count(&g, them)), (ours + 1, theirs + 1));

        // Popped: off again (the warrior is the head now).
        g.city_pop_order(c, 0, false, false);
        assert!(!g.plot_is_visible(plot, them));
        assert!(g.plot_is_visible(plot, us));
        assert_eq!((count(&g, us), count(&g, them)), (ours, theirs));
        assert!(g.ritual_sight.is_empty());

        // Put first again, then behind a new order: off.
        g.city_clear_order_queue(c);
        create(&mut g, c, project);
        assert!(g.plot_is_visible(plot, them));
        g.city_push_order(c, OrderType::ORDER_TRAIN, warrior.i(), -1, false, false, false, false);
        assert_eq!((count(&g, us), count(&g, them)), (ours, theirs));

        // The full sync agrees, and changes nothing more.
        g.city_clear_order_queue(c);
        create(&mut g, c, project);
        g.sync_ritual_sight();
        assert_eq!((count(&g, us), count(&g, them)), (ours + 1, theirs + 1));
        assert_eq!(g.ritual_sight.len(), 1);

        // The city destroyed during the ritual: its sight goes with it.
        g.city_kill(c, true);
        assert_eq!(count(&g, them), theirs);
        assert!(g.ritual_sight.is_empty());
        g.sync_ritual_sight();
        assert_eq!(count(&g, them), theirs);
    }

    /// The Tower of Mastery and the final Altar are rituals: seen by every team, their start and
    /// abandonment told to everyone, lost off the head of the queue, not bought with gold. Another
    /// building is none.
    #[test]
    fn a_lifeboat_building_is_a_ritual() {
        let (mut g, c) = game();
        g.log.enabled = true;
        let d = g.d;
        let gold = d.t::<HurryType>("HURRY_GOLD");
        let them = g.players[PlayerId(1)].team;
        let plot = g.city_plot(c);
        g.map.plots[plot].visibility_count[them] = 0;
        assert!(!g.building_is_ritual(d.t::<BuildingType>("BUILDING_MONUMENT")));
        let news = |g: &Game, verb: &str| g.log.entries.iter().filter(|e| e.player == Some(1) && e.text.contains(verb)).count();
        for name in ["BUILDING_TOWER_OF_MASTERY", "BUILDING_ALTAR_OF_THE_LUONNOTAR_FINAL"] {
            let b = d.t::<BuildingType>(name);
            let (began, abandoned) = (news(&g, " began "), news(&g, " abandoned "));
            g.city_clear_order_queue(c);
            g.city_push_order(c, OrderType::ORDER_CONSTRUCT, b.i(), -1, false, false, false, true);
            assert!(g.plot_is_visible(plot, them), "{name}: seen by the other team");
            assert!(g.city_ending_ritual(c).is_none(), "{name}: queued only");
            assert!(g.city_can_hurry(c, gold, true) && !g.city_can_hurry(c, gold, false), "{name}: no gold hurry");
            g.city_add_turn_production(c, 6);
            g.city_add_turn_production(c, 6);
            assert_eq!(g.city_ending_ritual(c), Some(Ritual::Building(b)));
            assert_eq!(news(&g, " began "), began + 1, "{name}: announced once");
            g.city_push_order(c, OrderType::ORDER_TRAIN, d.t::<UnitType>("UNIT_WARRIOR").i(), -1, false, false, false, false);
            assert_eq!(g.cities[c].building_production[b], 0, "{name}: production lost");
            assert_eq!(news(&g, " abandoned "), abandoned + 1);
            assert!(!g.plot_is_visible(plot, them));
        }
    }

    /// For an ordinary ritual (Rites of Oghma) and a world ritual (Warcry): put behind another
    /// order, the production is lost; a gold hurry is refused (shown, disabled); a population
    /// hurry and a great person's hurry are allowed.
    #[test]
    fn every_ritual_loses_its_production_off_the_head_and_takes_no_gold() {
        let (mut g, c) = game();
        let d = g.d;
        let (gold, pop) = (d.t::<HurryType>("HURRY_GOLD"), d.t::<HurryType>("HURRY_POPULATION"));
        assert!(g.hurry_is_gold(gold) && !g.hurry_is_gold(pop));
        let warrior = d.t::<UnitType>("UNIT_WARRIOR");
        for name in ["PROJECT_RITES_OF_OGHMA", "PROJECT_RITUAL_WARCRY"] {
            let project = d.t::<ProjectType>(name);
            assert!(g.project_is_ritual(project));
            g.city_clear_order_queue(c);
            create(&mut g, c, project);
            g.city_add_turn_production(c, 6);
            assert_eq!(g.city_ritual_in_progress(c), Some(Ritual::Project(project)), "{name}");
            // Appended behind it: kept.
            g.city_push_order(c, OrderType::ORDER_TRAIN, warrior.i(), -1, false, false, true, false);
            assert_eq!(g.cities[c].project_production[project], 6, "{name}");
            // Put behind a new order: lost.
            g.city_push_order(c, OrderType::ORDER_TRAIN, warrior.i(), -1, false, false, false, false);
            assert_eq!(g.cities[c].project_production[project], 0, "{name}: production lost");
            // Taken off the queue: lost.
            g.city_clear_order_queue(c);
            create(&mut g, c, project);
            g.city_add_turn_production(c, 4);
            g.city_pop_order(c, 0, false, false);
            assert_eq!(g.cities[c].project_production[project], 0, "{name}: production lost");

            // Gold: shown, refused.
            g.city_clear_order_queue(c);
            create(&mut g, c, project);
            assert!(g.city_can_hurry(c, gold, true), "{name}: the gold hurry is shown");
            assert!(!g.city_can_hurry(c, gold, false), "{name}: no gold hurry");
            let before = g.players[US].gold;
            g.city_hurry(c, gold);
            assert_eq!((g.cities[c].project_production[project], g.players[US].gold), (0, before), "{name}");
            // Population: allowed (with a citizen's worth of production left, in a city at peace).
            assert!(!g.city_is_disorder(c));
            let left = g.city_production_left(c);
            g.city_add_turn_production(c, left - 20);
            assert!(g.city_can_hurry(c, pop, false), "{name}: population hurry");
            let size = g.cities[c].population;
            g.city_hurry(c, pop);
            assert!(g.cities[c].population < size, "{name}: citizens spent");
            assert!(g.city_production_left(c) <= 0, "{name}: production added");
        }
        // A unit's hurry (a great person) is production, not gold: allowed on a ritual.
        let project = d.t::<ProjectType>("PROJECT_RITUAL_WARCRY");
        g.city_clear_order_queue(c);
        g.city_set_population(c, 8);
        create(&mut g, c, project);
        let engineer = d.t::<UnitType>("UNIT_ENGINEER");
        let (x, y) = (g.cities[c].x, g.cities[c].y);
        let u = g.player_init_unit(US, engineer, x, y, None, None);
        let plot = g.unit_plot(u);
        assert!(g.unit_can_hurry(u, plot, false), "a great person hurries a ritual");
        assert!(g.unit_hurry(u));
        assert!(g.cities[c].project_production[project] > 0);
    }
}
