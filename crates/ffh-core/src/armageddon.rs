//! The Armageddon ending and the lifeboats (docs/ARMAGEDDON_ENDING.md; not in FFH2).
//!
//! - **Before the counter reaches 100:** conquest and domination win as before. The
//!   Tower of Mastery and the final Altar of the Luonnotar win nothing: completing one adds
//!   [`LIFEBOAT_COUNTER`] to the counter and makes its city a lifeboat site. Hyborem and
//!   the Infernals arrive at [`HYBOREM_COUNTER`], and nothing else brings them before 100.
//! - **At 100** the counter stops, and the Armageddon events decide (docs/ARMAGEDDON_EVENTS.md,
//!   `deck/doom.rs`): with enough of them cleansed the final event starts, and Armageddon is averted
//!   if it is cleansed too.
//! - **Otherwise the ending begins** ([`Game::armageddon_begin`]), once every event has ended: a
//!   timer starts, the most cultured city is locked as a lifeboat, and Carcosa rises.
//!   Only conquest stays of the other victories. Carcosa rises for the Infernals (created if none
//!   live) and can never be razed.
//! - **The Raising of Carcosa** ([`Game::carcosa_ritual`]): a ritual of the Octopus Overlords' followers,
//!   once [`CORRUPTED_SEALS_NEEDED`] seals were corrupted, raises the city for its owner before that. It
//!   does not rise again: the Infernals' legion comes to their capital ([`Game::legion_owner`]).
//! - **The Endless Winter** ([`Winter`]): the Illians' own ending, from the ritual Ascension on, with a clock
//!   of its own.
//! - **The end** ([`Game::armageddon_test_victory`]): when the Endless Winter's clock runs out, its
//!   holder alone ([`Game::winter_holder`]). When Armageddon is averted, or at the turn limit with the
//!   counter below 100, the Elohim and the highest score beside them ([`Game::averted_winners`]).
//!   When the timer runs out, the mortal victory to every team that holds a lifeboat; if none does,
//!   the demonic victory to the demonic side.
//!
//! A lifeboat is a plot: the city standing on it is the lifeboat, whoever owns it, until a city
//! there is destroyed.

use crate::ffh::cards::world;
use crate::game::Game;
use crate::ids::*;
use crate::log::{Audience, LogMark};
use ffh_data::*;

/// The Endless Winter's clock is Armageddon's timer divided by this (50 turns at Normal).
pub const WINTER_DIVISOR: i32 = 2;
/// The counter (a percentage) at which the events, and the ending without them, are decided.
pub const ARMAGEDDON_COUNTER: i32 = 100;
/// The counter at which Hyborem and the Infernals arrive.
pub const HYBOREM_COUNTER: i32 = 25;
/// The counter points completing a lifeboat wonder, or the Ascension, adds.
pub const LIFEBOAT_COUNTER: i32 = 20;
/// A lifeboat wonder completed with less than this percent of the timer's length left puts the timer back up to it (30 turns at Normal, 20 at Quick): the others have that
/// long to answer.
pub const RESPITE_PERCENT: i32 = 30;
/// From this counter on, the most cultured city is shown to everyone.
pub const CULTURE_SHOWN_COUNTER: i32 = 75;
/// The culture level a city needs to be the culture lifeboat (FFH2's Legendary is ten times
/// as much, and no city reaches it before the counter reaches 100).
pub const CULTURE_LIFEBOAT_LEVEL: &str = "CULTURELEVEL_INFLUENTIAL";
/// The timer is the doom clock's length divided by this (100 turns at Normal), and the turn
/// limit the clock's length plus the timer (700 at Normal).
pub const TIMER_DIVISOR: i32 = 6;
/// Why a civilization that wins only the demonic way is not given a lifeboat
/// ([`Game::player_barred_from_lifeboat`]).
pub const LIFEBOAT_BY_CONQUEST: &str = "A civilization that can win only the Demonic victory can take a lifeboat only by conquest.";
/// Carcosa's population when it rises (above 1: a city that never grew is razed when taken).
pub const CARCOSA_POPULATION: i32 = 6;
/// Carcosa's garrison, the Infernals': this many of the best land unit in the world.
pub const CARCOSA_GARRISON: usize = 8;
/// A squad of Carcosa's legion: a full one, as the Pit Beast takes two places.
pub const LEGION_SQUAD: [&str; 4] = ["UNIT_PIT_BEAST", "UNIT_TAR_DEMON", "UNIT_LONGBOWMAN", "UNIT_LONGBOWMAN"];
/// The squads of the legion the Infernals are given as Carcosa rises. Another joins it every
/// [`Game::legion_turns`] while they hold the city.
pub const LEGION_FIRST: usize = 3;
/// The timer's length over the turns between two squads (10 turns at Normal).
pub const LEGION_DIVISOR: i32 = 10;
/// The ritual that raises Carcosa.
pub const CARCOSA_RITUAL: &str = "PROJECT_RAISING_OF_CARCOSA";
/// The corrupted seals in the world that ritual needs.
pub const CORRUPTED_SEALS_NEEDED: usize = 2;
/// The garrison of a Carcosa raised by the ritual: this many Stygian Guards, and
/// [`RITUAL_GARRISON_A_SEAL`] more for each corrupted seal beyond [`CORRUPTED_SEALS_NEEDED`].
pub const RITUAL_GARRISON: usize = 4;
pub const RITUAL_GARRISON_A_SEAL: usize = 2;
/// Carcosa is joined to at most this many landmasses.
pub const CARCOSA_BRIDGES: usize = 4;
/// A landmass of at least this many tiles is joined to Carcosa.
pub const MAJOR_LANDMASS_TILES: i32 = 20;
/// A water site within this many tiles of a major landmass is preferred, so the bridges are short.
pub const BRIDGE_REACH: i32 = 8;

/// What made a plot a lifeboat.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum LifeboatKind {
    /// The city that rises when the ending begins.
    Carcosa,
    /// The city a lifeboat wonder was completed in ([`Lifeboat::building`]).
    Wonder,
    /// The city with the most culture on the turn the ending began, of those at
    /// [`CULTURE_LIFEBOAT_LEVEL`] or above.
    Culture,
}

/// A lifeboat site.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Lifeboat {
    pub kind: LifeboatKind,
    /// The wonder of a [`LifeboatKind::Wonder`].
    pub building: Option<BuildingType>,
    pub plot: PlotIdx,
    /// A city on the plot was destroyed: no longer a lifeboat, for good.
    pub razed: bool,
}

/// The Endless Winter (docs/ARMAGEDDON_ENDING.md), begun by the ritual Ascension: if Auric
/// Ascended lives and his civilization holds the city he ascended in when its own clock runs out,
/// it alone wins. The Armageddon events and the ending neither wait for it nor change it. The city may change hands and be won back; Auric's death or the city's
/// destruction ends the winter for good.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Winter {
    /// Auric Ascended (the unit itself: no illusion of him counts).
    pub auric: UnitId,
    /// The city he ascended in.
    pub plot: PlotIdx,
    /// The game turn at which it is decided.
    pub ends: i32,
    /// He died, or the city was destroyed, or its clock ran out without him in it.
    pub over: bool,
}

/// The ending's state (`Game::armageddon`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Armageddon {
    /// The lifeboat sites, in the order made. Wonder sites are recorded before 100 too.
    pub lifeboats: Vec<Lifeboat>,
    /// The counter has reached 100: it no longer moves, and the turn limit no longer ends the game.
    pub reached: bool,
    /// The game turn the ending began: Armageddon came.
    pub began: Option<i32>,
    /// The timer's length in turns from its start; a late lifeboat lengthens it
    /// ([`Game::armageddon_respite_turns`]).
    pub timer: i32,
    /// The land bridges raised to Carcosa and to the Republic of Ash's island (land plots ships may
    /// enter), in plot order.
    pub bridges: Vec<PlotIdx>,
    /// The counter has passed [`HYBOREM_COUNTER`] and Hyborem has arrived.
    pub hyborem_done: bool,
    /// The Endless Winter, once Auric has ascended.
    pub winter: Option<Winter>,
    /// The lifeboat wonders that have put the timer back up, with who completed them: each does
    /// so once for each player, so razing and rebuilding one never delays the end again.
    pub respites: Vec<(PlayerId, BuildingType)>,
    /// The ritual raised Carcosa ([`Game::carcosa_raised`]), not the ending.
    pub carcosa_raised: bool,
}

/// How a civilization can win the ending.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct Sides {
    /// Wins by holding a lifeboat when the timer runs out.
    pub mortal: bool,
    /// Wins when the timer runs out and no civilization that can win the mortal victory holds a
    /// lifeboat.
    pub demonic: bool,
}

/// Why a player cannot raze a city of its own ([`Game::player_raze_own_refusal`]).
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum RazeOwnRefusal {
    NotOwner,
    /// Only the Infernals, the Scorched Host, the Sheaim and the civilization of Hyborem's
    /// Contract raze their own.
    NotDemonic,
    /// The game option without city razing.
    NoCityRazing,
    /// Its last city.
    LastCity,
    /// Carcosa, which nobody can raze.
    Carcosa,
}

fn civ(d: &GameData, name: &str) -> Option<CivilizationType> {
    d.ty::<CivilizationType>(name)
}

/// The Altar of the Luonnotar's stages, first to final, as building classes.
pub fn altar_stages(d: &GameData) -> Vec<BuildingClassType> {
    crate::ffh::cards::world_spells::ALTAR_STAGES.iter().filter_map(|n| d.ty::<BuildingClassType>(n)).collect()
}

/// The Tower of Mastery.
pub fn mastery_building(d: &GameData) -> Option<BuildingType> {
    d.ty::<BuildingType>("BUILDING_TOWER_OF_MASTERY")
}

/// The lesser towers (the Tower of Mastery needs [`mastery_towers_needed`] of them), in the
/// data's order.
pub fn mastery_towers(d: &GameData) -> Vec<BuildingClassType> {
    mastery_building(d).map_or(Vec::new(), |mastery| d.buildings[mastery].prereq_any_building_classes.clone())
}

/// How many of [`mastery_towers`] a player needs before the Tower of Mastery (two).
pub fn mastery_towers_needed(d: &GameData) -> usize {
    mastery_building(d).map_or(0, |mastery| d.buildings[mastery].prereq_any_building_classes_needed.max(0) as usize)
}

impl Game {
    // ------------------------------------------------------------------ numbers

    /// The timer's length at this game's speed: the doom clock's turns over [`TIMER_DIVISOR`].
    pub fn armageddon_timer_turns(&self) -> i32 {
        (self.doom_clock_turns() / TIMER_DIVISOR).max(1)
    }

    /// The Endless Winter's clock at this game's speed ([`WINTER_DIVISOR`]).
    pub fn winter_turns(&self) -> i32 {
        (self.armageddon_timer_turns() / WINTER_DIVISOR).max(1)
    }

    /// The turns the timer is put back up to when a lifeboat wonder is completed with fewer left ([`RESPITE_PERCENT`]).
    pub fn armageddon_respite_turns(&self) -> i32 {
        (self.armageddon_timer_turns() * RESPITE_PERCENT / 100).max(1)
    }

    /// Player `p` has completed lifeboat wonder `wonder` in the city on `plot`:
    /// with the timer running and too few turns left, it goes back up. Not for one who cannot win
    /// by it (a vassal, the demonic side alone), and once for each wonder of a player.
    fn armageddon_respite(&mut self, p: PlayerId, wonder: BuildingType, plot: PlotIdx) {
        let turns = self.armageddon_respite_turns();
        let team = self.players[p].team;
        let Some(began) = self.armageddon.began.filter(|_| self.armageddon_turns_left().is_some_and(|left| left < turns)) else { return };
        if !self.team_can_win(team) || !self.team_sides(team).mortal {
            return;
        }
        if self.armageddon.respites.contains(&(p, wonder)) {
            return;
        }
        self.armageddon.respites.push((p, wonder));
        let turn = self.game_turn();
        self.armageddon.timer = turn + turns - began;
        let at = self.map.xy(plot);
        self.log.msg_to_at(turn, Audience::Everyone, at, LogMark::Event, || format!("Armageddon's timer is back up to {turns} turns."));
    }

    /// The turn limit at this game's speed: the doom clock's turns plus the timer.
    pub fn armageddon_turn_limit(&self) -> i32 {
        self.doom_clock_turns() + self.armageddon_timer_turns()
    }

    /// Has the ending begun (the timer runs, Carcosa has risen)?
    #[inline]
    pub fn armageddon_began(&self) -> bool {
        self.armageddon.began.is_some()
    }

    /// The turns left on the timer (0 on its last turn's end); `None` before the ending.
    pub fn armageddon_turns_left(&self) -> Option<i32> {
        self.armageddon.began.map(|b| (b + self.armageddon.timer - self.game_turn()).max(0))
    }

    // ------------------------------------------------------------------ lifeboats

    /// The lifeboat sites that stand, once the ending has begun: one entry a plot (its
    /// first), in the order made. Before it nothing is a lifeboat yet.
    pub fn lifeboats_standing(&self) -> Vec<&Lifeboat> {
        if !self.armageddon_began() {
            return Vec::new();
        }
        let mut out: Vec<&Lifeboat> = Vec::new();
        for l in &self.armageddon.lifeboats {
            if !l.razed && self.map.plots[l.plot].plot_city.is_some() && !out.iter().any(|o| o.plot == l.plot) {
                out.push(l);
            }
        }
        out
    }

    /// Is city `c` a lifeboat now (the ending begun, its plot a standing site)?
    pub fn city_is_lifeboat(&self, c: CityId) -> bool {
        let plot = self.city_plot(c);
        self.armageddon_began() && self.armageddon.lifeboats.iter().any(|l| !l.razed && l.plot == plot)
    }

    /// Is city `c` a lifeboat site, before the ending or in it (a lifeboat wonder was completed in it)?
    pub fn city_is_lifeboat_site(&self, c: CityId) -> bool {
        let plot = self.city_plot(c);
        self.armageddon.lifeboats.iter().any(|l| !l.razed && l.plot == plot)
    }

    /// Is city `c` Carcosa?
    pub fn city_is_carcosa(&self, c: CityId) -> bool {
        let plot = self.city_plot(c);
        self.armageddon.lifeboats.iter().any(|l| !l.razed && l.kind == LifeboatKind::Carcosa && l.plot == plot)
    }

    /// May player `p` not get city `c` without conquering it: a lifeboat's site, and `p` can win only
    /// the demonic way (the owner's ruling, 2027-01-01)? Every hand-over that is no conquest asks
    /// it: trades, gifts, votes, revolts, spells.
    pub fn player_barred_from_lifeboat(&self, p: PlayerId, c: CityId) -> bool {
        self.city_is_lifeboat_site(c) && self.player_demonic_only(p)
    }

    /// A city nobody can raze, destroy, move, trade or give away: Carcosa. It changes hands only
    /// by conquest (or a culture flip, to a civilization that can win by it).
    pub fn city_raze_protected(&self, c: CityId) -> bool {
        self.city_is_carcosa(c)
    }

    /// The team a lifeboat on `plot` counts for: its city's owner's team, or that team's master
    /// when it is a vassal that could win the mortal victory itself (a vassal never wins; what it
    /// holds is its master's). A demonic-only vassal's lifeboat stays its own, so it counts for
    /// nobody's mortal victory. `None` for the barbarians' and with no city.
    pub fn lifeboat_holder(&self, plot: PlotIdx) -> Option<TeamId> {
        let c = self.map.plots[plot].plot_city.filter(|&c| self.cities.contains(c))?;
        let owner = self.cities[c].owner;
        if self.player_is_barbarian(owner) {
            return None;
        }
        let team = self.players[owner].team;
        if !self.player_sides(owner).mortal {
            return Some(team);
        }
        Some(self.team_master(team).unwrap_or(team))
    }

    /// The most cultured city now: among the cities at [`CULTURE_LIFEBOAT_LEVEL`] or higher, the
    /// one with the most of its owner's culture (ties: the lower city id), the barbarians' and those
    /// of civilizations that win only the demonic way aside.
    /// It is locked as a lifeboat when the ending begins ([`Game::armageddon_begin`]);
    /// `None` while no city is at that level.
    pub fn most_cultured_city(&self) -> Option<CityId> {
        let floor = self.d.ty::<CultureLevelType>(CULTURE_LIFEBOAT_LEVEL)?;
        self.cities
            .ids()
            .into_iter()
            .filter(|&c| self.cities[c].culture_level >= Some(floor) && !self.player_is_barbarian(self.cities[c].owner) && !self.player_demonic_only(self.cities[c].owner))
            .max_by_key(|&c| (self.city_culture(c, self.cities[c].owner), std::cmp::Reverse(c)))
    }

    /// The stage of the Altar of the Luonnotar player `p` has, counted from 1 (each stage
    /// replaces the one before; the last is a lifeboat wonder); `None` with no altar.
    pub fn player_altar_stage(&self, p: PlayerId) -> Option<usize> {
        altar_stages(self.d).iter().rposition(|&bc| self.players[p].building_class_count[bc] > 0).map(|i| i + 1)
    }

    /// The lesser towers player `p` has, in [`mastery_towers`]' order.
    pub fn player_mastery_towers(&self, p: PlayerId) -> Vec<BuildingClassType> {
        mastery_towers(self.d).into_iter().filter(|&bc| self.players[p].building_class_count[bc] > 0).collect()
    }

    /// Is `p` a land bridge to Carcosa or to the Republic of Ash's island (land that ships may enter)?
    #[inline]
    pub fn plot_is_raised_bridge(&self, p: PlotIdx) -> bool {
        !self.armageddon.bridges.is_empty() && self.armageddon.bridges.binary_search(&p).is_ok()
    }

    /// A lifeboat wonder (`BuildingInfo::lifeboat`) was completed in city `c`: the counter rises
    /// by [`LIFEBOAT_COUNTER`] and the city's plot is a lifeboat site.
    pub fn armageddon_building_built(&mut self, c: CityId, building: BuildingType) {
        if !self.d.buildings[building].lifeboat {
            return;
        }
        let plot = self.city_plot(c);
        self.armageddon.lifeboats.push(Lifeboat { kind: LifeboatKind::Wonder, building: Some(building), plot, razed: false });
        let change = world::counter_change_for_points(self, LIFEBOAT_COUNTER);
        self.change_global_counter(change);
        let turn = self.game_turn();
        let name = self.cities[c].name.clone();
        let wonder = self.d.text.name(&self.d.buildings[building].base.description).to_string();
        let at = (self.cities[c].x, self.cities[c].y);
        self.log.msg_to_at(turn, Audience::Everyone, at, LogMark::Event, || {
            format!("{wonder} is complete in {name}: the Armageddon counter rises by {LIFEBOAT_COUNTER}, and {name} is a lifeboat if Armageddon comes.")
        });
        self.armageddon_respite(self.cities[c].owner, building, plot);
    }

    /// A city on `plot` was destroyed (not one changing hands): the plot is no lifeboat any more.
    pub fn armageddon_city_destroyed(&mut self, plot: PlotIdx, name: &str) {
        let mut was = false;
        for l in self.armageddon.lifeboats.iter_mut() {
            if l.plot == plot && !l.razed {
                l.razed = true;
                was = true;
            }
        }
        if self.winter().is_some_and(|w| w.plot == plot) {
            let (x, y) = self.map.xy(plot);
            self.winter_end((x, y), format!("{name}, where Auric ascended, is destroyed"));
        }
        if was && self.armageddon_began() {
            let turn = self.game_turn();
            let left = self.lifeboats_standing().len();
            let (x, y) = self.map.xy(plot);
            self.log.msg_to_at(turn, Audience::Everyone, (x, y), LogMark::City, || format!("The lifeboat {name} is destroyed. Lifeboats left: {left}."));
        }
    }

    // ------------------------------------------------------------------ the Endless Winter

    /// Auric has ascended in the city on `plot`: the counter rises by [`LIFEBOAT_COUNTER`], the
    /// Endless Winter begins, and everyone learns of it and sees where the city is.
    pub(crate) fn armageddon_auric_ascended(&mut self, auric: UnitId, plot: PlotIdx) {
        self.armageddon.winter = Some(Winter { auric, plot, ends: self.game_turn() + self.winter_turns(), over: false });
        let change = world::counter_change_for_points(self, LIFEBOAT_COUNTER);
        self.change_global_counter(change);
        for t in self.team_ids().collect::<Vec<_>>() {
            if self.team_is_alive(t) {
                self.plot_set_revealed(plot, t, true, false, None, true);
            }
        }
        let turn = self.game_turn();
        let city = self.map.plots[plot].plot_city.map(|c| self.cities[c].name.clone()).unwrap_or_default();
        let owner = self.units[auric].owner;
        let who = self.player_get_name(owner);
        let turns = self.winter_turns();
        self.log.msg_to_at(turn, Audience::Everyone, self.map.xy(plot), LogMark::Event, || {
            format!("Auric ascends in {city}: the Armageddon counter rises by {LIFEBOAT_COUNTER}, and the Endless Winter begins. If Auric Ascended is alive and {who} holds {city} in {turns} turns, {who} alone wins.")
        });
    }

    /// The turns left on the Endless Winter's clock, while it can still win.
    pub fn winter_turns_left(&self) -> Option<i32> {
        self.winter().map(|w| (w.ends - self.game_turn()).max(0))
    }

    /// The Endless Winter, while it can still win.
    pub fn winter(&self) -> Option<&Winter> {
        self.armageddon.winter.as_ref().filter(|w| !w.over)
    }

    /// The city Auric ascended in, while the Endless Winter can still win (whoever holds it).
    pub fn winter_city(&self) -> Option<CityId> {
        self.map.plots[self.winter()?.plot].plot_city.filter(|&c| self.cities.contains(c))
    }

    /// The player Auric Ascended serves, while the Endless Winter can still win (lent to a
    /// crusade, his lender).
    pub fn winter_player(&self) -> Option<PlayerId> {
        let u = self.winter()?.auric;
        self.units.get(u).map(|unit| unit.lent.as_ref().map_or(unit.owner, |l| l.lender))
    }

    /// The team that would win the Endless Winter now: Auric's, if it holds the city he ascended
    /// in and can win (no vassal, not of the demonic side alone).
    pub fn winter_holder(&self) -> Option<TeamId> {
        let team = self.players[self.winter_player()?].team;
        let holds = self.players[self.cities[self.winter_city()?].owner].team == team;
        (holds && self.team_can_win(team) && self.team_sides(team).mortal).then_some(team)
    }

    /// Unit `new` takes the place of `old` (`unit_convert`: lent to a crusade and back): it is
    /// Auric Ascended now.
    pub(crate) fn winter_unit_converted(&mut self, new: UnitId, old: UnitId) {
        if let Some(w) = self.armageddon.winter.as_mut().filter(|w| w.auric == old) {
            w.auric = new;
        }
    }

    /// Unit `u` is gone for good: if it is Auric Ascended, so is the Endless Winter.
    pub(crate) fn winter_unit_gone(&mut self, u: UnitId) {
        if self.winter().is_some_and(|w| w.auric == u) {
            let at = (self.units[u].x, self.units[u].y);
            self.winter_end(at, "Auric Ascended is dead".to_string());
        }
    }

    fn winter_end(&mut self, at: (i32, i32), why: String) {
        if let Some(w) = self.armageddon.winter.as_mut() {
            w.over = true;
        }
        let turn = self.game_turn();
        self.log.msg_to_at(turn, Audience::Everyone, at, LogMark::Event, || format!("{why}. The Endless Winter is over."));
    }

    // ------------------------------------------------------------------ sides

    /// The civilization of Hyborem's Contract's ritual.
    pub fn contract_project(&self) -> Option<ProjectType> {
        self.d.ty::<ProjectType>("PROJECT_HYBOREMS_CONTRACT")
    }

    /// Has team `t` completed Hyborem's Contract? Irrevocable.
    pub fn team_has_contract(&self, t: TeamId) -> bool {
        self.contract_project().is_some_and(|p| self.teams[t].project_count[p] > 0)
    }

    /// How player `p`'s civilization can win the ending: the Infernals, the Scorched Host, the
    /// Sheaim and a civilization of Hyborem's Contract the demonic way only, everyone else the
    /// mortal way only.
    pub fn player_sides(&self, p: PlayerId) -> Sides {
        if self.player_get_civilization_type(p).is_some_and(|c| self.civ_demonic_only(c)) {
            return Sides { mortal: false, demonic: true };
        }
        if self.team_has_contract(self.players[p].team) {
            return Sides { mortal: false, demonic: true };
        }
        Sides { mortal: true, demonic: false }
    }

    /// Can civilization `civ` win only the demonic way, whoever plays it?
    pub fn civ_demonic_only(&self, c: CivilizationType) -> bool {
        ["CIVILIZATION_INFERNAL", "CIVILIZATION_SCORCHED_HOST", "CIVILIZATION_SHEAIM"].into_iter().any(|name| Some(c) == civ(self.d, name))
    }

    /// Can player `p` win only the demonic way ([`Game::player_sides`])?
    pub fn player_demonic_only(&self, p: PlayerId) -> bool {
        let s = self.player_sides(p);
        s.demonic && !s.mortal
    }

    /// Can team `t` win anything: alive, a civilization (not a minor one), and nobody's vassal
    /// (a vassal always loses).
    fn team_can_win(&self, t: TeamId) -> bool {
        self.team_is_alive(t) && !self.team_is_minor_civ(t) && !self.team_is_a_vassal(t)
    }

    /// The sides of team `t`: those of any of its living members (the Mercurians' teammate
    /// shares their victory).
    pub fn team_sides(&self, t: TeamId) -> Sides {
        let mut s = Sides { mortal: false, demonic: false };
        for p in self.civ_player_ids() {
            if self.players[p].alive && self.players[p].team == t {
                let ps = self.player_sides(p);
                s.mortal |= ps.mortal;
                s.demonic |= ps.demonic;
            }
        }
        s
    }

    // ------------------------------------------------------------------ razing one's own

    /// Why player `p` cannot raze its own city `c`; `None` when it can.
    pub fn player_raze_own_refusal(&self, p: PlayerId, c: CityId) -> Option<RazeOwnRefusal> {
        if self.cities[c].owner != p {
            return Some(RazeOwnRefusal::NotOwner);
        }
        if !self.player_sides(p).demonic {
            return Some(RazeOwnRefusal::NotDemonic);
        }
        if self.city_raze_protected(c) {
            return Some(RazeOwnRefusal::Carcosa);
        }
        if self.is_option(GameOptionType::GAMEOPTION_NO_CITY_RAZING) {
            return Some(RazeOwnRefusal::NoCityRazing);
        }
        if self.players[p].num_cities() <= 1 {
            return Some(RazeOwnRefusal::LastCity);
        }
        None
    }

    /// Player `p` razes its own city `c` (the Infernals, the Scorched Host, the Sheaim,
    /// Hyborem's Contract): as a conqueror's razing, whatever its culture there. Returns whether
    /// it was razed.
    pub fn player_raze_own(&mut self, p: PlayerId, c: CityId) -> bool {
        if self.player_raze_own_refusal(p, c).is_some() {
            return false;
        }
        self.player_raze_unchecked(p, c);
        true
    }

    // ------------------------------------------------------------------ the turn

    /// Each game turn, after the Armageddon events: Hyborem at [`HYBOREM_COUNTER`], and the ending
    /// once the counter has reached 100 and every event has ended, unless the final event was
    /// cleansed.
    pub fn armageddon_do_turn(&mut self) {
        if self.is_option(GameOptionType::GAMEOPTION_NO_GLOBAL_COUNTER) {
            return;
        }
        let counter = self.get_global_counter();
        if !self.armageddon.hyborem_done && counter >= HYBOREM_COUNTER {
            self.armageddon.hyborem_done = true;
            self.armageddon_summon_hyborem();
        }
        self.armageddon.reached |= counter >= ARMAGEDDON_COUNTER;
        if !self.armageddon_began() && self.armageddon.reached && self.doom_over() && !self.doom_averted() {
            self.armageddon_begin();
        } else if !self.armageddon_began() && counter >= CULTURE_SHOWN_COUNTER {
            self.show_most_cultured_city();
        } else if self.armageddon.began.is_some_and(|b| self.game_turn() > b && (self.game_turn() - b) % self.legion_turns() == 0) {
            if let Some((p, at)) = self.legion_owner().and_then(|p| Some((p, self.legion_plot(p)?))) {
                self.legion_arrives(p, at, 1);
            }
        }
    }

    /// The turns between two squads of Carcosa's legion at this game's speed ([`LEGION_DIVISOR`]).
    pub fn legion_turns(&self) -> i32 {
        (self.armageddon_timer_turns() / LEGION_DIVISOR).max(1)
    }

    /// Carcosa, while the Infernals hold it.
    fn infernal_carcosa(&self) -> Option<CityId> {
        let l = self.armageddon.lifeboats.iter().find(|l| !l.razed && l.kind == LifeboatKind::Carcosa)?;
        let c = self.map.plots[l.plot].plot_city?;
        let p = self.cities[c].owner;
        (!self.player_is_crusade_host(p) && self.player_get_civilization_type(p) == civ(self.d, "CIVILIZATION_INFERNAL")).then_some(c)
    }

    /// Whom the legion joins once the ending has begun: the Infernals, while they hold Carcosa; where
    /// the ritual raised it, while they live.
    pub fn legion_owner(&self) -> Option<PlayerId> {
        if !self.armageddon_began() {
            None
        } else if self.armageddon.carcosa_raised {
            self.infernal_player()
        } else {
            self.infernal_carcosa().map(|c| self.cities[c].owner)
        }
    }

    /// Where the legion of `p` arrives: in Carcosa; where the ritual raised it, in `p`'s capital (without
    /// one, in its first city; without a city, beside its first unit).
    fn legion_plot(&self, p: PlayerId) -> Option<PlotIdx> {
        if !self.armageddon.carcosa_raised {
            return self.infernal_carcosa().map(|c| self.city_plot(c));
        }
        let city = self.player_get_capital_city(p).or_else(|| self.players[p].cities.first().copied());
        city.map(|c| self.city_plot(c)).or_else(|| self.players[p].units.iter().find_map(|&u| self.unit_plot_opt(u)))
    }

    /// Does player `p` pay nothing for its units: the one the legion joins ([`Game::legion_owner`])?
    /// One city could not pay for it.
    pub fn player_army_is_free(&self, p: PlayerId) -> bool {
        self.legion_owner() == Some(p)
    }

    /// `n` squads of the legion arrive on `plot` for `p`. They have Mobility I, as Hyborem's first
    /// troops do.
    fn legion_arrives(&mut self, p: PlayerId, plot: PlotIdx, n: usize) {
        let d = self.d;
        let mobility = d.t::<PromotionType>("PROMOTION_MOBILITY1");
        let (x, y) = self.map.xy(plot);
        let place = self.map.plots[plot].plot_city.map(|c| format!(" in {}", self.cities[c].name)).unwrap_or_default();
        for name in LEGION_SQUAD.iter().cycle().take(n * LEGION_SQUAD.len()) {
            let u = self.player_init_unit(p, d.t::<UnitType>(name), x, y, Some(UnitAIType::UNITAI_ATTACK_CITY), None);
            self.unit_set_has_promotion(u, mobility, true);
        }
        let turn = self.game_turn();
        self.log.msg_to_at(turn, Audience::Players(vec![p]), (x, y), LogMark::Event, || match n {
            1 => format!("A squad of demons arrived{place}."),
            n => format!("{n} squads of demons arrived{place}."),
        });
    }

    /// The city the ending would lock is on every civilization's map; those who see it for the first time
    /// are told.
    fn show_most_cultured_city(&mut self) {
        let Some(c) = self.most_cultured_city() else { return };
        let plot = self.city_plot(c);
        let teams: Vec<TeamId> = self.team_ids().filter(|&t| self.team_is_alive(t) && !self.map.plots[plot].revealed[t]).collect();
        if teams.is_empty() {
            return;
        }
        for &t in &teams {
            self.plot_set_revealed(plot, t, true, false, None, true);
        }
        let audience = self.audience_where(|p| teams.contains(&self.players[p].team));
        let name = self.cities[c].name.clone();
        let who = self.player_get_name(self.cities[c].owner);
        self.log.msg_to_at(self.game_turn(), audience, self.map.xy(plot), LogMark::City, || {
            format!("{name} ({who}) is the most cultured city: a lifeboat if it still is when Armageddon comes.")
        });
    }

    /// The living Infernals (the first, with several; never a crusade's Host against them).
    pub fn infernal_player(&self) -> Option<PlayerId> {
        let infernal = civ(self.d, "CIVILIZATION_INFERNAL")?;
        self.civ_player_ids().find(|&p| self.players[p].alive && !self.player_is_crusade_host(p) && self.player_get_civilization_type(p) == Some(infernal))
    }

    /// Has a civilization of the Infernals ever been in this game?
    pub fn infernals_ever(&self) -> bool {
        let infernal = civ(self.d, "CIVILIZATION_INFERNAL");
        infernal.is_some() && self.player_ids().any(|p| self.players[p].ever_alive && self.player_get_civilization_type(p) == infernal)
    }

    /// The living civilizations' capitals' plots.
    fn capital_plots(&self) -> Vec<PlotIdx> {
        world::civ_players(self).into_iter().filter_map(|p| self.player_get_capital_city(p)).map(|c| self.city_plot(c)).collect()
    }

    /// The distance from `plot` to the nearest of `to` (a large number with none).
    fn nearest_distance(&self, plot: PlotIdx, to: &[PlotIdx]) -> i32 {
        let (x, y) = self.map.xy(plot);
        to.iter()
            .map(|&q| {
                let (qx, qy) = self.map.xy(q);
                self.plot_distance(x, y, qx, qy)
            })
            .min()
            .unwrap_or(i32::MAX / 2)
    }

    /// The plot among `candidates` farthest from every capital (ties: the lower plot index).
    fn farthest_from_capitals(&self, candidates: impl Iterator<Item = PlotIdx>) -> Option<PlotIdx> {
        let capitals = self.capital_plots();
        candidates.map(|q| (self.nearest_distance(q, &capitals), std::cmp::Reverse(q))).max().map(|(_, q)| q.0)
    }

    /// Hyborem and the Infernals arrive, if they were never in the game:
    /// on unowned land as far as possible from every capital, or on owned land if there is none,
    /// knowing the world's techs.
    pub fn armageddon_summon_hyborem(&mut self) {
        if !self.infernals_ever() {
            self.infernals_enter(HYBOREM_COUNTER);
        }
    }

    /// Hyborem and the Infernals (without him, if they came before) arrive at `counter` ([`Game::armageddon_summon_hyborem`]'s place).
    fn infernals_enter(&mut self, counter: i32) {
        if civ(self.d, "CIVILIZATION_INFERNAL").is_none() {
            return;
        }
        let free = self.farthest_from_capitals(self.map.plot_ids().filter(|&q| world::free_site(self, q, None)));
        let open = |g: &Game, q: PlotIdx| !g.plot_is_water(q) && !g.plot_is_impassable(q) && g.map.plots[q].plot_city.is_none() && g.map.plots[q].units.is_empty();
        let Some(site) = free.or_else(|| self.farthest_from_capitals(self.map.plot_ids().filter(|&q| open(self, q)))) else { return };
        let who = if self.infernals_ever() { "The Infernals" } else { "Hyborem and the Infernals" };
        self.infernals_arrive(site);
        let turn = self.game_turn();
        let (x, y) = self.map.xy(site);
        self.log.msg_to_at(turn, Audience::Everyone, (x, y), LogMark::Event, || format!("Armageddon {counter}: {who} enter the game."));
    }

    /// Armageddon comes: the timer starts, the most cultured city is locked, and Carcosa rises.
    pub fn armageddon_begin(&mut self) {
        let turn = self.game_turn();
        self.armageddon.began = Some(turn);
        self.armageddon.reached = true;
        self.armageddon.timer = self.armageddon_timer_turns();
        let timer = self.armageddon.timer;
        self.log.msg_to(turn, Audience::Everyone, || {
            format!("Armageddon. The world ends in {timer} turns. Hold a lifeboat when the timer runs out to win a Mortal victory. If nobody does, the demonic side wins.")
        });

        // The most cultured city, locked now.
        if let Some(c) = self.most_cultured_city() {
            let plot = self.city_plot(c);
            self.armageddon.lifeboats.push(Lifeboat { kind: LifeboatKind::Culture, building: None, plot, razed: false });
            let name = self.cities[c].name.clone();
            let at = (self.cities[c].x, self.cities[c].y);
            self.log.msg_to_at(turn, Audience::Everyone, at, LogMark::Event, || format!("{name}, the most cultured city, is a lifeboat."));
        }

        if self.carcosa_risen() {
            self.legion_without_carcosa();
        } else {
            self.carcosa_rise();
        }
    }

    /// The ending begins with Carcosa risen already: the Infernals' first squads come to their capital.
    /// Where none live they arrive as at [`HYBOREM_COUNTER`] (without Hyborem), the squads with them.
    fn legion_without_carcosa(&mut self) {
        let living = self.infernal_player();
        if living.is_none() {
            self.infernals_enter(ARMAGEDDON_COUNTER);
        }
        let Some(p) = living.or_else(|| self.infernal_player()) else { return };
        self.learn_the_worlds_techs(p);
        if let Some(at) = self.legion_plot(p) {
            self.legion_arrives(p, at, LEGION_FIRST);
        }
    }

    // ------------------------------------------------------------------ Carcosa

    /// The ritual that raises Carcosa.
    pub fn carcosa_ritual(&self) -> Option<ProjectType> {
        self.d.ty::<ProjectType>(CARCOSA_RITUAL)
    }

    /// Has Carcosa risen, by the ritual or with the ending?
    pub fn carcosa_risen(&self) -> bool {
        self.armageddon.lifeboats.iter().any(|l| l.kind == LifeboatKind::Carcosa)
    }

    /// `p` has completed the ritual: Carcosa rises for it, guarded by Stygian Guards.
    pub(crate) fn carcosa_raised(&mut self, p: PlayerId) {
        if self.carcosa_risen() {
            return;
        }
        let Some((c, water, shown)) = self.carcosa_found(|_| Some(p)) else { return };
        self.armageddon.carcosa_raised = true;
        let more = self.doom_corrupted().saturating_sub(CORRUPTED_SEALS_NEEDED);
        self.carcosa_guard(c, self.d.t::<UnitType>("UNIT_STYGIAN_GUARD"), RITUAL_GARRISON + more * RITUAL_GARRISON_A_SEAL);
        let who = self.player_get_name(p);
        self.carcosa_shown(c, &shown, water, who);
    }

    /// `n` units of type `unit` hold Carcosa, the city `c`.
    fn carcosa_guard(&mut self, c: CityId, unit: UnitType, n: usize) {
        let (p, x, y) = (self.cities[c].owner, self.cities[c].x, self.cities[c].y);
        for _ in 0..n {
            self.player_init_unit(p, unit, x, y, Some(UnitAIType::UNITAI_CITY_DEFENSE), None);
        }
    }

    /// The Infernals `p` know the world's techs (not as a Dominion: its techs are its master's).
    fn learn_the_worlds_techs(&mut self, p: PlayerId) {
        let team = self.players[p].team;
        for tech in world::world_techs(self) {
            if !self.player_is_dominion(p) && !self.team_is_has_tech(team, Some(tech)) {
                self.team_set_has_tech(team, tech, true, Some(p), false, false);
            }
        }
    }

    /// The land areas joined to Carcosa: those of [`MAJOR_LANDMASS_TILES`] tiles or more.
    pub(crate) fn major_landmasses(&self) -> Vec<AreaId> {
        let mut out: Vec<AreaId> = self.map.areas.iter().filter(|(_, a)| !a.water && a.num_tiles >= MAJOR_LANDMASS_TILES).map(|(id, _)| id).collect();
        out.sort();
        out
    }

    /// Carcosa's site: a water tile with open water for two tiles around it and no city near, as
    /// far as possible from every capital (first among those within [`BRIDGE_REACH`] of a major
    /// landmass, so the bridges are short), or else one with water all around it; with no such
    /// water, unowned land a city can stand on; with none, any open land. The flag is whether it
    /// is water.
    fn carcosa_site(&self) -> Option<(PlotIdx, bool)> {
        let range = self.d.defines.min_city_range.max(1);
        let water_site = |g: &Game, q: PlotIdx, clear: i32| {
            if !g.plot_is_water(q) || g.map.plots[q].sea_ice {
                return false;
            }
            let (x, y) = g.map.xy(q);
            let r = range.max(clear);
            for dx in -r..=r {
                for dy in -r..=r {
                    match g.plot_xy(x, y, dx, dy) {
                        Some(n) => {
                            if g.map.plots[n].plot_city.is_some() || (dx.abs() <= clear && dy.abs() <= clear && !g.plot_is_water(n)) {
                                return false;
                            }
                        }
                        None => {
                            if dx.abs() <= clear && dy.abs() <= clear {
                                return false;
                            }
                        }
                    }
                }
            }
            true
        };
        let major = self.major_landmasses();
        let near_major = |g: &Game, q: PlotIdx| {
            let (x, y) = g.map.xy(q);
            (-BRIDGE_REACH..=BRIDGE_REACH).any(|dx| {
                (-BRIDGE_REACH..=BRIDGE_REACH).any(|dy| g.plot_xy(x, y, dx, dy).is_some_and(|n| g.map.plots[n].area.is_some_and(|a| major.binary_search(&a).is_ok())))
            })
        };
        let open: Vec<PlotIdx> = self.map.plot_ids().filter(|&q| water_site(self, q, range.max(2))).collect();
        let near: Vec<PlotIdx> = open.iter().copied().filter(|&q| near_major(self, q)).collect();
        let tight = || self.map.plot_ids().filter(|&q| water_site(self, q, 1)).collect::<Vec<_>>();
        let found = self
            .farthest_from_capitals(near.into_iter())
            .or_else(|| self.farthest_from_capitals(open.into_iter()))
            .or_else(|| self.farthest_from_capitals(tight().into_iter()));
        if let Some(q) = found {
            return Some((q, true));
        }
        if let Some(q) = self.farthest_from_capitals(self.map.plot_ids().filter(|&q| world::free_site(self, q, None))) {
            return Some((q, false));
        }
        let open = |g: &Game, q: PlotIdx| !g.plot_is_water(q) && !g.plot_is_impassable(q) && g.map.plots[q].plot_city.is_none();
        self.farthest_from_capitals(self.map.plot_ids().filter(|&q| open(self, q))).map(|q| (q, false))
    }

    /// Turns water plot `p` to land (ships on it move to the nearest water first, their cargo
    /// with them).
    fn raise_land(&mut self, p: PlotIdx, avoid: &[bool]) {
        if !self.plot_is_water(p) {
            return;
        }
        for u in self.map.plots[p].units.clone() {
            if self.units.contains(u) && !self.units[u].death_delay && !self.unit_is_cargo(u) {
                crate::deck::doom_cards::move_to_water(self, u, avoid);
            }
        }
        self.plot_set_plot_type(p, PlotType::PLOT_LAND, true);
        if let Some(land) = opt_from_i32::<TerrainType>(self.d.defines.land_terrain) {
            self.plot_set_terrain_type(p, land, true);
        }
    }

    /// The water plots of a bridge from land plot `target` to `site`, step by step: each the plot nearest
    /// `site`, up to `island` around it.
    pub(crate) fn bridge_between(&self, target: PlotIdx, site: PlotIdx, island: &[PlotIdx]) -> Vec<PlotIdx> {
        let (sx, sy) = self.map.xy(site);
        let mut out = Vec::new();
        let mut at = target;
        for _ in 0..(self.map.plots.len()) {
            let (ax, ay) = self.map.xy(at);
            let next = (0..DirectionType::NUM)
                .filter_map(|i| {
                    let n = self.plot_direction(ax, ay, DirectionType::from_usize(i))?;
                    let (nx, ny) = self.map.xy(n);
                    Some((self.plot_distance(nx, ny, sx, sy), i, n))
                })
                .min();
            let Some((_, _, next)) = next else { break };
            if next == site || island.contains(&next) {
                break;
            }
            if self.plot_is_water(next) && !out.contains(&next) {
                out.push(next);
            }
            at = next;
        }
        out
    }

    /// Turns the water of `island` and `bridges` to land; ships may enter the bridges.
    pub(crate) fn raise_island(&mut self, island: &[PlotIdx], bridges: &[PlotIdx]) {
        let mut rising = vec![false; self.map.plots.len()];
        for &q in island.iter().chain(bridges) {
            rising[q.idx()] = true;
        }
        for &q in island.iter().chain(bridges) {
            self.raise_land(q, &rising);
        }
        self.armageddon.bridges.extend_from_slice(bridges);
        self.armageddon.bridges.sort();
        self.armageddon.bridges.dedup();
    }

    /// Every living team sees `plots`.
    pub(crate) fn reveal_to_everyone(&mut self, plots: &[PlotIdx]) {
        for t in self.team_ids().collect::<Vec<_>>() {
            if self.team_is_alive(t) {
                for &q in plots {
                    self.plot_set_revealed(q, t, true, false, None, true);
                }
            }
        }
    }

    /// Carcosa rises with the ending: for the Infernals (a new Infernal player when none live), with a
    /// garrison and a legion.
    pub fn carcosa_rise(&mut self) {
        let infernals = |g: &mut Game| g.infernal_player().or_else(|| civ(g.d, "CIVILIZATION_INFERNAL").map(|_| g.infernals_new_player()));
        let Some((c, water, shown)) = self.carcosa_found(infernals) else { return };
        let holder = self.cities[c].owner;
        if let Some(unit) = self.carcosa_garrison_unit() {
            self.carcosa_guard(c, unit, CARCOSA_GARRISON);
        }
        // The Infernals know the world's techs again (their first were those of the counter at
        // [`HYBOREM_COUNTER`]), and march out with a legion.
        self.learn_the_worlds_techs(holder);
        self.legion_arrives(holder, self.city_plot(c), LEGION_FIRST);
        self.carcosa_shown(c, &shown, water, "the Infernals".to_string());
    }

    /// Carcosa's city `c`, held and guarded now: it chooses its production, and everyone sees where it
    /// is (`shown`) and learns that `who` holds it.
    fn carcosa_shown(&mut self, c: CityId, shown: &[PlotIdx], water: bool, who: String) {
        // Founded outside its owner's turn: a governed city chooses its production at once, so
        // that it never reaches a turn's end without (as `city_governance_acquired`).
        let holder = self.cities[c].owner;
        if self.city_is_governed(c) && !self.players[holder].turn_active && self.cities[c].order_queue.is_empty() {
            self.city_choose_production(c, None, None, None, false, false);
        }
        self.reveal_to_everyone(shown);
        let turn = self.game_turn();
        let at = (self.cities[c].x, self.cities[c].y);
        self.log.msg_to_at(turn, Audience::Everyone, at, LogMark::City, || {
            let (from, when) = (if water { " from the sea" } else { "" }, if self.armageddon.began.is_some() { "" } else { " if Armageddon comes" });
            format!("Carcosa rises{from}. It is a lifeboat{when}, held by {who}. It cannot be razed.")
        });
    }

    /// Carcosa is founded: its site and the water around it become a small landmass, joined by land
    /// bridges one tile wide (which ships may enter) to the nearest major landmasses, and the city
    /// stands on it for `holder` (asked once the land is there). The city, whether it came out of
    /// water, and the land to show.
    fn carcosa_found(&mut self, holder: impl FnOnce(&mut Game) -> Option<PlayerId>) -> Option<(CityId, bool, Vec<PlotIdx>)> {
        let (site, water) = self.carcosa_site()?;
        let (sx, sy) = self.map.xy(site);
        let mut island: Vec<PlotIdx> = vec![site];
        if water {
            for dx in -1..=1 {
                for dy in -1..=1 {
                    if let Some(q) = self.plot_xy(sx, sy, dx, dy) {
                        if !island.contains(&q) {
                            island.push(q);
                        }
                    }
                }
            }
            island.sort();

            // The bridges' targets, named before the map changes: the nearest plot of each of
            // the nearest major landmasses.
            let mut targets: Vec<(i32, PlotIdx)> = Vec::new();
            for area in self.major_landmasses() {
                let nearest = self
                    .map
                    .plot_ids()
                    .filter(|&q| self.map.plots[q].area == Some(area))
                    .map(|q| {
                        let (qx, qy) = self.map.xy(q);
                        (self.plot_distance(sx, sy, qx, qy), q)
                    })
                    .min();
                if let Some(t) = nearest {
                    targets.push(t);
                }
            }
            targets.sort();
            targets.truncate(CARCOSA_BRIDGES);

            let mut bridges: Vec<PlotIdx> = Vec::new();
            for &(_, target) in &targets {
                for q in self.bridge_between(target, site, &island) {
                    if !bridges.contains(&q) {
                        bridges.push(q);
                    }
                }
            }
            bridges.sort();

            self.raise_island(&island, &bridges);
        }

        let holder = holder(self)?;
        let c = self.player_init_city(holder, sx, sy, true, true);
        if !self.cities.contains(c) {
            return None;
        }
        self.cities[c].name = "Carcosa".to_string();
        self.city_set_population(c, CARCOSA_POPULATION);
        self.armageddon.lifeboats.push(Lifeboat { kind: LifeboatKind::Carcosa, building: None, plot: site, razed: false });
        // (It costs no maintenance, and counts for no other city's, from now on.)
        self.player_update_maintenance(holder);
        let shown = island.iter().chain(&self.armageddon.bridges).copied().collect();
        Some((c, water, shown))
    }

    // ------------------------------------------------------------------ the end

    /// The teams that win the mortal victory now: those that can win it and hold a standing
    /// lifeboat (a vassal's counts for its master), in team order.
    pub fn mortal_winners(&self) -> Vec<TeamId> {
        let mut out: Vec<TeamId> = self.lifeboats_standing().iter().filter_map(|l| self.lifeboat_holder(l.plot)).filter(|&t| self.team_can_win(t) && self.team_sides(t).mortal).collect();
        out.sort();
        out.dedup();
        out
    }

    /// The teams that win the demonic victory when the timer runs out and nobody wins the mortal
    /// one, in team order (never a crusade's Host, which has its target's civilization type).
    pub fn demonic_winners(&self) -> Vec<TeamId> {
        self.civ_team_ids().filter(|&t| self.team_can_win(t) && !self.team_is_crusade_host(t) && self.team_sides(t).demonic).collect()
    }

    /// The teams that win when Armageddon is averted, or when the turn limit comes before it, in team
    /// order: the Elohim's, and the highest score's among the others (every team tied for it). Never
    /// a crusade's Host, nor a team that can win the demonic way only.
    pub fn averted_winners(&self) -> Vec<TeamId> {
        let can: Vec<TeamId> = self.civ_team_ids().filter(|&t| self.team_can_win(t) && !self.team_is_crusade_host(t) && self.team_sides(t).mortal).collect();
        let is_elohim = |t: TeamId| self.civ_player_ids().any(|p| self.players[p].alive && self.players[p].team == t && self.player_is_elohim(p));
        let best = can.iter().filter(|&&t| !is_elohim(t)).map(|&t| self.team_score[t]).max();
        can.into_iter().filter(|&t| is_elohim(t) || Some(self.team_score[t]) == best).collect()
    }

    /// The unit of Carcosa's garrison: the best defender among the ordinary land units a living
    /// civilization can train now (no hero, no limited class, nothing only summoned or loosed
    /// by an Armageddon card), ties to the lower type; the Warrior when there is none.
    pub fn carcosa_garrison_unit(&self) -> Option<UnitType> {
        let d = self.d;
        let players: Vec<PlayerId> = self.civ_player_ids().filter(|&p| self.players[p].alive && !self.player_is_barbarian(p) && !self.players[p].cities.is_empty()).collect();
        d.units
            .keys()
            .filter(|&u| {
                let info = &d.units[u];
                info.domain_type == Some(DomainType::DOMAIN_LAND)
                    && info.defense_rating() > 0
                    && info.unit_class_type.is_some_and(|uc| !crate::utils::is_limited_unit_class(d, uc))
                    && info.production_cost > 0
                    // (Its own civilization's unit too: `player_can_train` does not ask whose it is.)
                    && players.iter().any(|&p| self.player_offers_unit(p, u) && self.player_can_train(p, u, false, false, false))
            })
            .max_by_key(|&u| (d.units[u].defense_rating(), d.units[u].rating(), std::cmp::Reverse(u)))
            .or_else(|| d.ty::<UnitType>("UNIT_WARRIOR"))
    }

    /// The victory `f` picks, if the game has it.
    fn ending_victory(&self, f: fn(&VictoryInfo) -> bool) -> Option<VictoryType> {
        self.d.victories.keys().find(|&v| f(&self.d.victories[v]) && self.is_victory_valid(v))
    }

    /// The ending's victories, tested each game turn after the others (`test_victory`): when the
    /// Endless Winter's clock has run out, its holder's alone (without one, the winter is over); once
    /// Armageddon is averted, the averted victory; when the timer has run out, the mortal victory to
    /// the lifeboats' holders, or the demonic victory if there are none (nobody wins if no demonic
    /// civilization is left); with the counter below 100, the turn limit's.
    pub fn armageddon_test_victory(&mut self) {
        if self.victory.is_some() {
            return;
        }
        if let Some(plot) = self.winter().filter(|w| self.game_turn() >= w.ends).map(|w| w.plot) {
            if let (Some(t), Some(v)) = (self.winter_holder(), self.ending_victory(|i| i.winter)) {
                self.set_winners(vec![t], v);
                return;
            }
            let name = self.winter_city().map(|c| self.cities[c].name.clone()).unwrap_or_default();
            self.winter_end(self.map.xy(plot), format!("Auric's civilization does not hold {name}"));
        }
        if self.doom_averted() {
            if let Some(v) = self.ending_victory(|i| i.averted) {
                let winners = self.averted_winners();
                self.set_winners(winners, v);
            }
            return;
        }
        if let Some(began) = self.armageddon.began {
            if self.game_turn() >= began + self.armageddon.timer {
                let mortal = self.mortal_winners();
                if !mortal.is_empty() {
                    if let Some(v) = self.ending_victory(|i| i.mortal) {
                        self.set_winners(mortal, v);
                    }
                } else if let Some(v) = self.ending_victory(|i| i.demonic) {
                    let winners = self.demonic_winners();
                    self.set_winners(winners, v);
                } else if let Some(v) = self.ending_victory(|i| i.mortal) {
                    self.set_winners(Vec::new(), v);
                }
            }
            return;
        }
        if !self.armageddon.reached && self.max_turns() > 0 && self.elapsed_game_turns >= self.max_turns() {
            if let Some(v) = self.ending_victory(|i| i.end_score) {
                let winners = self.averted_winners();
                self.set_winners(winners, v);
            }
        }
    }
}
