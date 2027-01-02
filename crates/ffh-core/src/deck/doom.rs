//! The Armageddon events (docs/ARMAGEDDON_EVENTS.md): eight ordinary events, one at each threshold
//! of the counter from 20 to 90, and a final event at 100.
//!
//! - **The deal** ([`Game::doom_deal`]), while the map is made: slot by slot from the lowest, one
//!   card from those whose first threshold is the slot. A card with several stages (the Four
//!   Horsemen) takes the later slots it names. Each event has a **site**, a unique feature of the
//!   map, placed with the deal: an event that was dealt always happens.
//! - **Start:** when the counter first reaches the threshold. Everyone is told and sees the site,
//!   and its guards appear on it.
//! - **End:** *cleansed* or *failed*, for good. A land combat unit that stands on the site for
//!   [`ACT_TURNS`] turns ([`FINAL_ACT_TURNS`] for the final event) cleanses the event for everyone, or defiles it: the event fails at once,
//!   and the defiler is rewarded. Some events are cleansed by killing what came out of the site.
//!   An event that nobody ended in [`Game::doom_event_turns`] turns fails.
//! - **Corruption** ([`Game::player_can_corrupt`]): a follower of the Octopus Overlords defiles a seal
//!   by *corrupting* it: all that defiling is, and more ([`Game::doom_corrupt`]).
//! - **The tally:** with more than half of the ordinary events cleansed, the final event starts
//!   once the counter has reached 100 and the others have ended; cleansed, it averts Armageddon.
//!   Otherwise the Apocalypse strikes and the ending begins (`armageddon.rs`).
//!
//! The cards are code ([`CARDS`], `deck/doom_cards.rs`): a name (text `TXT_KEY_<key>`), what the
//! event does (`_HELP`) and its three results (`_CLEANSED`, `_FAILED`, `_DEFILED`). A slot holds a
//! card by its key, so a save does not depend on the table's order.

use crate::deck::doom_cards::{self, CARDS};
use crate::game::Game;
use crate::ids::*;
use crate::log::{Audience, DoomNews};
use ffh_data::*;

/// A card of the Armageddon deck: one event, or one for each of its stages.
pub struct DoomCard {
    /// `DOOM_<NAME>`.
    pub key: &'static str,
    /// The thresholds of its events: the first is the slot it is dealt to, the others the slots
    /// its later stages take.
    pub stages: &'static [i32],
    /// The unique feature that is its site.
    pub site: &'static str,
    /// Cleansed by killing what came out of the site (`DoomSlot::units`), not at the site.
    pub kill: bool,
    /// Whether the game can have it (its options), asked at the deal; `None`: always.
    pub valid: Option<fn(&Game) -> bool>,
    /// Whether the site can be on this plot, asked at the deal; `None`: anywhere its feature goes.
    pub site_ok: Option<fn(&Game, PlotIdx) -> bool>,
    /// Whoever breaks its seal gets research for it ([`Game::doom_end_research`]).
    pub breaks_for_research: bool,
    /// The event of slot `i` starts. (The slot is running and its site shown.)
    pub start: fn(&mut Game, usize),
    /// The event of slot `i` has ended, by [`DoomSlot::state`] and [`DoomSlot::by`]; with the unit
    /// that cleansed or defiled it at the site.
    pub end: fn(&mut Game, usize, Option<UnitId>),
    /// Each turn while it runs or lasts.
    pub turn: Option<fn(&mut Game, usize)>,
}

/// The slots, in counter order. The last is the final event's.
pub const SLOTS: [i32; 9] = [20, 30, 40, 50, 60, 70, 80, 90, 100];

/// The final event's threshold.
pub const FINAL: i32 = 100;

/// The turns a unit stands on a site to cleanse or defile its event, at every speed
/// ([`Game::doom_act_turns`]).
pub const ACT_TURNS: i32 = 3;

/// The same for the final event, at Normal speed (scaled as [`EVENT_TURNS`]): long enough for the
/// others to come and fight for the site.
pub const FINAL_ACT_TURNS: i32 = 10;

/// The state religion and the technology that make breaking a seal corrupting it
/// ([`Game::player_can_corrupt`]).
pub const CORRUPTION_RELIGION: &str = "RELIGION_OCTOPUS_OVERLORDS";
/// The religion whose followers get [`PROPHECY_TRAIT`] for the seals they restore.
pub const PROPHECY_RELIGION: &str = "RELIGION_THE_ORDER";
/// The trait of who restored a seal as a follower of the Order, while it follows it (Prophesied Heroes).
pub const PROPHECY_TRAIT: &str = "TRAIT_PROPHESIED_HEROES";
pub const CORRUPTION_TECH: &str = "TECH_MESSAGE_FROM_THE_DEEP";
/// What corrupting a seal gives: a Great Bard.
pub const CORRUPTION_GIFT: &str = "UNIT_ARTIST";

/// The research for ending an event with a unit of one's own: this for the first slot's, twice this
/// for the second's, and so on, at every game speed. Little on purpose: most civilizations end an
/// event when it is convenient, and it matters to those of [`Game::doom_end_golden_age`].
pub const SEAL_RESEARCH: i32 = 100;

/// The turns an event runs, at Normal speed.
pub const EVENT_TURNS: i32 = 30;

/// A landmass of at least this many tiles is preferred for a site.
const SITE_LANDMASS: i32 = 20;

/// The doom clock (not in FFH2; the owner's decision, 2026-11-21): the turns, at Normal speed,
/// in which the clock alone takes the counter from 0 to 100 (scaled by the game speed's
/// `victory_delay_percent`). It was 300 until 2026-12-22, when the owner
/// halved the clock's rate; since 2027-01-02 nothing else moves the counter.
pub const CLOCK_TURNS: i32 = 600;

/// How far an event has come.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub enum DoomState {
    /// The counter has not reached it.
    #[default]
    Waiting,
    Running,
    Cleansed,
    Failed,
}

/// A unit cleansing or defiling the event of the site it stands on.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct SiteAct {
    pub unit: UnitId,
    pub defile: bool,
    /// The turns left.
    pub left: i32,
}

/// A slot of the dealt deck: one event, or none.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DoomSlot {
    /// Its threshold (a percentage of the counter's limit, as `get_global_counter`).
    pub threshold: i32,
    /// The card (its key) and the stage of it this slot plays; `None`: no event.
    pub card: Option<(String, u8)>,
    pub state: DoomState,
    /// The plot of its unique feature.
    pub site: Option<PlotIdx>,
    /// The game turn at whose end it fails, while it runs.
    pub ends: Option<i32>,
    /// Who cleansed it, or who defiled it (`None`, failed: its turns ran out).
    pub by: Option<PlayerId>,
    /// The units whose death cleanses it (`DoomCard::kill`).
    pub units: Vec<UnitId>,
    /// The guards of its site: they hold it while the event runs.
    pub guards: Vec<UnitId>,
    /// What its card named at the start: plot indices.
    pub targets: Vec<i32>,
    /// The game turn at whose end a failed event's lasting effect is over.
    pub until: Option<i32>,
    /// The players with a land combat unit on the site.
    pub holders: Vec<PlayerId>,
    /// Who is cleansing or defiling it (one unit a team).
    pub acts: Vec<SiteAct>,
    /// It was defiled by corrupting it ([`Game::player_can_corrupt`]).
    pub corrupted: bool,
    /// It was cleansed by a follower of the Order ([`Game::player_prophecies`]).
    pub prophesied: bool,
}

/// Units that never attack a player (a defiler's reward).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DoomTruce {
    pub units: Vec<UnitId>,
    pub player: PlayerId,
    /// The game turn at whose end it is over; `None`: never.
    pub until: Option<i32>,
}

/// The Armageddon events as dealt (`Game::doom`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Doom {
    /// The slots have been dealt (while the map is made).
    pub dealt: bool,
    pub slots: Vec<DoomSlot>,
    pub truces: Vec<DoomTruce>,
    /// Units that stay within [`doom_cards::LEASH`] tiles of a plot.
    pub leashed: Vec<(UnitId, PlotIdx)>,
    /// The units of `DoomSlot::units` that are dead but not yet gone (`unit_kill`'s delay), and their
    /// killers.
    pub slain: Vec<(UnitId, PlayerId)>,
}

/// Why a unit cannot cleanse or defile an event ([`Game::unit_doom_act_refusal`]).
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum DoomActRefusal {
    /// No event runs at the site it stands on (or it stands on none).
    NoEvent,
    /// Not a land combat unit of a civilization (or a summon that will vanish).
    NotCombatUnit,
    /// The event is cleansed by killing this unit.
    KillInstead(UnitId),
    /// A combat unit of another civilization stands on the site.
    Blocked(PlayerId),
}

/// The card with this key.
pub fn find(key: &str) -> Option<&'static DoomCard> {
    CARDS.iter().find(|c| c.key == key)
}

impl DoomSlot {
    /// Is it an ordinary event (not the final one, nor an empty slot)?
    pub fn ordinary(&self) -> bool {
        self.card.is_some() && self.threshold < FINAL
    }

    pub fn running(&self) -> bool {
        self.state == DoomState::Running
    }

    pub fn ended(&self) -> bool {
        matches!(self.state, DoomState::Cleansed | DoomState::Failed)
    }
}

impl Game {
    // ------------------------------------------------------------------ the clock

    /// The doom clock's length in turns at this game's speed: the clock alone brings the counter
    /// from 0 to 100 in this many turns ([`CLOCK_TURNS`] at Normal).
    pub fn doom_clock_turns(&self) -> i32 {
        (CLOCK_TURNS * self.d.game_speeds[self.game_speed_type()].victory_delay_percent / 100).max(1)
    }

    /// The raw counter points the clock has added once `turns` game turns are played (before
    /// GAMEOPTION_DOUBLE_GLOBAL_COUNTER doubles them): the limit spread evenly over the clock.
    fn doom_clock_points(&self, turns: i32) -> i32 {
        (self.global_counter_limit as i64 * turns as i64 / self.doom_clock_turns() as i64) as i32
    }

    /// The doom clock's tick, each game turn before the deck is checked: the counter rises by
    /// the clock's points for this turn (`change_global_counter`, so the game options apply).
    pub fn doom_clock_tick(&mut self) {
        let n = self.elapsed_game_turns;
        let add = self.doom_clock_points(n + 1) - self.doom_clock_points(n);
        self.change_global_counter(add);
    }

    /// The turns until the clock brings the counter to `percent` (0 once it is there).
    pub fn doom_turns_until(&self, percent: i32) -> i32 {
        let limit = self.global_counter_limit.max(1) as i64;
        let rate = if self.is_option(GameOptionType::GAMEOPTION_DOUBLE_GLOBAL_COUNTER) { 2 } else { 1 };
        let missing = (limit * percent as i64 - self.global_counter as i64 * 100).max(0);
        let whole = limit * 100 * rate;
        ((missing * self.doom_clock_turns() as i64 + whole - 1) / whole) as i32
    }

    /// The clock's calculation for the counter's tooltip: its change a turn, worked out. Empty
    /// with GAMEOPTION_NO_GLOBAL_COUNTER, and once the counter has reached 100.
    pub fn doom_clock_calc(&self) -> Vec<String> {
        if self.is_option(GameOptionType::GAMEOPTION_NO_GLOBAL_COUNTER) || self.armageddon.reached {
            return Vec::new();
        }
        let double = self.is_option(GameOptionType::GAMEOPTION_DOUBLE_GLOBAL_COUNTER);
        let turns = self.doom_clock_turns();
        // The change in hundredths of a point a turn.
        let rate = 10000 * if double { 2 } else { 1 } / turns;
        let times = if double { " × 2" } else { "" };
        vec![format!("Per turn: 100 ÷ {turns} turns{times} = +{}.{:02}.", rate / 100, rate % 100)]
    }

    /// The turns a unit stands on slot `i`'s site to cleanse or defile its event.
    pub fn doom_act_turns(&self, i: usize) -> i32 {
        if self.doom.slots[i].threshold == FINAL {
            (FINAL_ACT_TURNS * self.d.game_speeds[self.game_speed_type()].victory_delay_percent / 100).max(ACT_TURNS)
        } else {
            ACT_TURNS
        }
    }

    /// The turns an event runs at this game's speed ([`EVENT_TURNS`] at Normal).
    pub fn doom_event_turns(&self) -> i32 {
        (EVENT_TURNS * self.d.game_speeds[self.game_speed_type()].victory_delay_percent / 100).max(1)
    }

    /// The failing seal closest to breaking, the last seal aside: the one the Elegy of the Sheaim and the
    /// Hallowing of the Elohim move.
    pub fn doom_next_to_break(&self) -> Option<usize> {
        let failing = |i: &usize| self.doom.slots[*i].ordinary() && self.doom.slots[*i].running();
        (0..self.doom.slots.len()).filter(failing).filter_map(|i| Some((self.doom.slots[i].ends?, i))).min().map(|(_, i)| i)
    }

    /// The turns `project` moves a failing seal by, at this game's speed (`ProjectInfo::seal_turns`).
    pub fn project_seal_turns(&self, project: ProjectType) -> i32 {
        self.d.projects[project].seal_turns * self.d.game_speeds[self.game_speed_type()].victory_delay_percent / 100
    }

    /// `project` is complete: if it moves a failing seal, the one closest to breaking breaks sooner
    /// (this turn at the soonest) or later, never with more turns left than a seal starts with.
    pub(crate) fn doom_move_seal(&mut self, project: ProjectType) {
        let change = self.project_seal_turns(project);
        if change == 0 || self.armageddon.reached {
            return;
        }
        let Some(i) = self.doom_next_to_break() else { return };
        let turn = self.game_turn();
        let Some(ends) = self.doom.slots[i].ends else { return };
        self.doom.slots[i].ends = Some((ends + change).clamp(turn, (turn + self.doom_event_turns() - 1).max(ends)));
        let (name, seal) = (self.d.text.name(&self.d.projects[project].base.description).to_string(), self.doom_seal_name(i));
        let left = self.doom_turns_left(i).unwrap_or(0);
        let xy = self.doom.slots[i].site.map(|q| self.map.xy(q));
        let turns = if left == 1 { "1 turn".to_string() } else { format!("{left} turns") };
        self.log.msg_doom(turn, xy, DoomNews::Act, || format!("{name}: {seal} now breaks in {turns}."));
    }

    // ------------------------------------------------------------------ the deal

    /// The cards that may be dealt to the slot at `threshold` now: first threshold `threshold`,
    /// not dealt elsewhere, every later stage's slot free, and valid in this game.
    fn doom_slot_candidates(&self, threshold: i32) -> Vec<&'static DoomCard> {
        let free = |t: i32| self.doom.slots.iter().any(|s| s.threshold == t && s.card.is_none() && s.state == DoomState::Waiting);
        CARDS
            .iter()
            .filter(|c| c.stages.first() == Some(&threshold) && c.stages.iter().all(|&t| free(t)))
            .filter(|c| c.valid.map_or(true, |f| f(self)))
            .collect()
    }

    /// Deals the events and places the unique features they need (while the map is made; and for an
    /// older save, the thresholds still ahead). The final event first, then the slots from the
    /// lowest: a card drawn evenly from those the slot can have, whose feature finds a place.
    /// Nothing with GAMEOPTION_NO_GLOBAL_COUNTER.
    pub fn doom_deal(&mut self) {
        if self.is_option(GameOptionType::GAMEOPTION_NO_GLOBAL_COUNTER) {
            return;
        }
        self.doom = Doom { dealt: true, ..Default::default() };
        self.doom.slots = SLOTS.iter().map(|&threshold| DoomSlot { threshold, ..Default::default() }).collect();
        self.doom_deal_free_slots();
    }

    /// Deals a card to every slot that waits without one.
    pub(crate) fn doom_deal_free_slots(&mut self) {
        for t in std::iter::once(FINAL).chain(SLOTS.into_iter().filter(|&t| t != FINAL)) {
            let mut cards = self.doom_slot_candidates(t);
            while !cards.is_empty() {
                let k = self.soren_rand_num(cards.len() as i32, "Armageddon deal") as usize;
                let c = cards.remove(k);
                let Some(site) = self.doom_place_site(c) else { continue };
                for (stage, &at) in c.stages.iter().enumerate() {
                    if let Some(s) = self.doom.slots.iter_mut().find(|s| s.threshold == at) {
                        s.card = Some((c.key.to_string(), stage as u8));
                        s.site = Some(site);
                    }
                }
                break;
            }
        }
    }

    /// The plot of card `c`'s feature, placed if it is not on the map: on a plot the map script
    /// prefers, else any the feature may be on, a large landmass first; with none, on any open
    /// tile. `None` with no place at all.
    pub(crate) fn doom_place_site(&mut self, c: &DoomCard) -> Option<PlotIdx> {
        let d = self.d;
        let imp = d.ty::<ImprovementType>(c.site)?;
        let ok = |g: &Game, q: PlotIdx| c.site_ok.map_or(true, |f| f(g, q));
        if let Some(q) = self.map.plot_ids().find(|&q| self.map.plots[q].improvement_type == Some(imp)) {
            return ok(self, q).then_some(q);
        }
        let water = d.improvements[imp].water;
        let mut preferred = self.map_script.clone().unique_improvement_plots(self, imp).unwrap_or_default();
        preferred.sort();
        let open = |g: &Game, q: PlotIdx| {
            let pl = &g.map.plots[q];
            pl.improvement_type.is_none() && pl.bonus_type.is_none() && pl.plot_city.is_none() && pl.units.is_empty() && g.plot_is_water(q) == water && !g.plot_is_impassable(q)
        };
        // The best rank first: how fit the plot is for the feature.
        let mut best: (i32, Vec<PlotIdx>) = (-1, Vec::new());
        for q in self.map.plot_ids() {
            if !open(self, q) || !ok(self, q) {
                continue;
            }
            let large = water || self.map.plots[q].area.is_some_and(|a| self.map.areas[a].num_tiles >= SITE_LANDMASS);
            let free = self.map.plots[q].owner.is_none();
            let fits = self.unique_improvement_plot_valid(q, imp);
            let liked = preferred.binary_search(&q).is_ok();
            let rank = i32::from(free) * 8 + i32::from(large) * 4 + i32::from(fits) * 2 + i32::from(fits && liked);
            if rank > best.0 {
                best = (rank, Vec::new());
            }
            if rank == best.0 {
                best.1.push(q);
            }
        }
        if best.1.is_empty() {
            return None;
        }
        let q = best.1[self.soren_rand_num(best.1.len() as i32, "Armageddon site") as usize];
        self.plot_set_improvement_type(q, Some(imp));
        self.plot_set_feature_type(q, None);
        Some(q)
    }

    // ------------------------------------------------------------------ what is known

    /// The card of a slot and its stage.
    pub fn doom_slot_card(&self, i: usize) -> Option<(&'static DoomCard, usize)> {
        let (key, stage) = self.doom.slots.get(i)?.card.as_ref()?;
        Some((find(key)?, *stage as usize))
    }

    /// The slot of stage `stage` of the card `key`, if it was dealt.
    pub fn doom_slot_of(&self, key: &str, stage: usize) -> Option<&DoomSlot> {
        self.doom.slots.iter().find(|s| s.card.as_ref().is_some_and(|(k, st)| k == key && *st as usize == stage))
    }

    /// The name of slot `i`'s event (a Horseman's own).
    pub fn doom_slot_name(&self, i: usize) -> String {
        let Some((c, stage)) = self.doom_slot_card(i) else { return String::new() };
        let own = format!("TXT_KEY_{}_{}", c.key, stage + 1);
        let key = if c.stages.len() > 1 { own } else { format!("TXT_KEY_{}", c.key) };
        self.d.text.get(&key).to_string()
    }

    /// The name of slot `i`'s site.
    pub fn doom_site_name(&self, i: usize) -> String {
        let site = self.doom_slot_card(i).and_then(|(c, _)| self.d.ty::<ImprovementType>(c.site));
        site.map_or(String::new(), |imp| self.d.text.name(&self.d.improvements[imp].base.description).to_string())
    }

    /// Slot `i`'s site inside a sentence: `the Standing Stones`, `Letum Frigus`.
    pub fn doom_site_place(&self, i: usize) -> String {
        let bare = ["IMPROVEMENT_AIFON_ISLE", "IMPROVEMENT_BRADELINES_WELL", "IMPROVEMENT_LETUM_FRIGUS", "IMPROVEMENT_ODIOS_PRISON", "IMPROVEMENT_YGGDRASIL"];
        let name = self.doom_site_name(i);
        if self.doom_slot_card(i).is_some_and(|(c, _)| bare.contains(&c.site)) { name } else { format!("the {name}") }
    }

    /// Slot `i`'s seal inside a sentence: `the seal at the Standing Stones (Volcanic Spring)`.
    pub fn doom_seal_name(&self, i: usize) -> String {
        format!("the seal at {} ({})", self.doom_site_place(i), self.doom_slot_name(i))
    }

    /// The turns slot `i`'s event still runs, this one included.
    pub fn doom_turns_left(&self, i: usize) -> Option<i32> {
        self.doom.slots[i].ends.map(|e| (e - self.game_turn() + 1).max(0))
    }

    /// Does `p` know slot `i`'s event and site: started, or `p` is Elohim, or it is among the next
    /// events that the Orrery of Ceridwen shows its owner?
    pub fn doom_slot_known(&self, p: PlayerId, i: usize) -> bool {
        let Some(slot) = self.doom.slots.get(i) else { return false };
        if slot.state != DoomState::Waiting || self.player_is_elohim(p) {
            return true;
        }
        let extra = self.player_doom_sight(p);
        extra > 0
            && (0..self.doom.slots.len())
                .filter(|&j| self.doom.slots[j].state == DoomState::Waiting && self.doom.slots[j].ordinary())
                .take(extra)
                .any(|j| j == i)
    }

    /// Is `p`'s civilization the Elohim (who know every event from the first turn)?
    pub fn player_is_elohim(&self, p: PlayerId) -> bool {
        let elohim = self.d.ty::<CivilizationType>("CIVILIZATION_ELOHIM");
        elohim.is_some() && self.player_get_civilization_type(p) == elohim && !self.player_is_crusade_host(p)
    }

    /// Is `p`'s civilization the Sheaim (whose broken seals stay open as wild gates)?
    pub fn player_is_sheaim(&self, p: PlayerId) -> bool {
        let sheaim = self.d.ty::<CivilizationType>("CIVILIZATION_SHEAIM");
        sheaim.is_some() && self.player_get_civilization_type(p) == sheaim && !self.player_is_crusade_host(p)
    }

    /// The seals that `p` broke with a unit of its own, the last one included. Its Planar Gates are
    /// the stronger for each (`ffh::planar_gate`).
    pub fn player_seals_broken(&self, p: PlayerId) -> i32 {
        self.doom.slots.iter().filter(|s| s.state == DoomState::Failed && s.by == Some(p)).count() as i32
    }

    /// Does `p` corrupt the seals it breaks: the Octopus Overlords its state religion, and Message from
    /// the Deep known? There is no breaking one without corrupting it then.
    pub fn player_can_corrupt(&self, p: PlayerId) -> bool {
        let d = self.d;
        let overlords = d.ty::<ReligionType>(CORRUPTION_RELIGION);
        let tech = d.ty::<TechType>(CORRUPTION_TECH);
        overlords.is_some()
            && self.player_get_state_religion(p) == overlords
            && tech.is_some_and(|t| self.team_is_has_tech(self.players[p].team, Some(t)))
            && !self.player_is_barbarian(p)
            && !self.player_is_crusade_host(p)
    }

    /// The seals of this game that were corrupted, whoever did it.
    pub fn doom_corrupted(&self) -> usize {
        self.doom.slots.iter().filter(|s| s.corrupted).count()
    }

    /// The end that `p` gets a golden age for bringing about with a unit of its own (at the site, or
    /// by the kill): the Elohim for a seal restored, the Sheaim and the Infernals for one broken.
    pub fn doom_end_golden_age(&self, p: PlayerId) -> Option<DoomState> {
        let breakers = ["CIVILIZATION_SHEAIM", "CIVILIZATION_INFERNAL"];
        if self.player_is_elohim(p) {
            Some(DoomState::Cleansed)
        } else if self.player_get_civilization_type(p).is_some_and(|c| breakers.contains(&self.d.type_name(c))) && !self.player_is_crusade_host(p) {
            Some(DoomState::Failed)
        } else {
            None
        }
    }

    /// The end that `p` wants every event to have, whatever it does to others: the one it gets a golden
    /// age for, else the cleansing for a follower of the Order ([`PROPHECY_TRAIT`]) that could win more
    /// than the Demonic victory.
    pub fn doom_stake(&self, p: PlayerId) -> Option<DoomState> {
        let sides = self.player_sides(p);
        self.doom_end_golden_age(p).or_else(|| (self.player_follows_prophecy(p) && !(sides.demonic && !sides.mortal)).then_some(DoomState::Cleansed))
    }

    // ------------------------------------------------------------------ Prophesied Heroes

    /// Is the Order the state religion of `p`?
    pub fn player_follows_prophecy(&self, p: PlayerId) -> bool {
        let order = self.d.ty::<ReligionType>(PROPHECY_RELIGION);
        order.is_some() && self.player_get_state_religion(p) == order && !self.player_is_barbarian(p) && !self.player_is_crusade_host(p)
    }

    /// The level of `p`'s [`PROPHECY_TRAIT`]: the ordinary seals it restored as a follower of the Order.
    pub fn player_prophecies(&self, p: PlayerId) -> i32 {
        self.doom.slots.iter().filter(|s| s.prophesied && s.by == Some(p)).count() as i32
    }

    /// The happiness of `p`'s cities from its traits that give it for each seal restored
    /// (`TraitInfo::seal_happiness`).
    pub fn player_seal_happiness(&self, p: PlayerId) -> i32 {
        let per: i32 = self.d.traits.keys().filter(|&t| self.players[p].traits[t]).map(|t| self.d.traits[t].seal_happiness).sum();
        if per == 0 { 0 } else { per * self.player_prophecies(p) }
    }

    /// [`PROPHECY_TRAIT`] comes and goes with the Order as `p`'s state religion, once it restored a seal
    /// as its follower. As it comes, the units `p` has get the promotions it gives new ones.
    pub(crate) fn player_update_prophecy(&mut self, p: PlayerId) {
        let d = self.d;
        let Some(t) = d.ty::<TraitType>(PROPHECY_TRAIT) else { return };
        let has = self.player_prophecies(p) > 0 && self.player_follows_prophecy(p);
        if self.players[p].traits[t] == has {
            return;
        }
        self.player_set_has_trait(p, t, has);
        if !has {
            return;
        }
        let info = &d.traits[t];
        for u in self.players[p].units.clone() {
            if self.unit_promotion_combat_type(u).is_some_and(|c| info.free_promotion_unit_combat[c]) {
                for promotion in d.promotions.keys().filter(|&q| info.free_promotion[q]) {
                    self.unit_set_has_promotion(u, promotion, true);
                }
            }
        }
    }

    /// `p`, a follower of the Order, restored a seal with the units of `squad`: the one with the most
    /// experience that is no Hero yet becomes one (the first of several).
    fn prophesied_hero(&mut self, p: PlayerId, squad: &[UnitId]) {
        let Some(hero) = crate::army::hero_promotion(self.d).filter(|_| self.player_follows_prophecy(p)) else { return };
        let fit = |u: UnitId| {
            self.units.get(u).is_some_and(|unit| unit.owner == p && !unit.death_delay && unit.duration == 0 && !unit.battle_summon && unit.lent.is_none() && !unit.has_promotion[hero]) && !self.unit_is_city_guard(u)
        };
        let mut best: Option<UnitId> = None;
        for &u in squad.iter().filter(|&&u| fit(u)) {
            if best.map_or(true, |b| self.units[u].experience > self.units[b].experience) {
                best = Some(u);
            }
        }
        let Some(u) = best else { return };
        self.unit_set_has_promotion(u, hero, true);
        let (turn, xy, name) = (self.game_turn(), self.map.xy(self.unit_plot(u)), self.unit_get_name(u));
        self.log.msg_doom(turn, Some(xy), DoomNews::Cleansed, || format!("{name} becomes a Hero."));
    }

    /// The running events that end with the death of one of `units`.
    pub(crate) fn doom_hunts_of(&self, units: &[UnitId]) -> Vec<usize> {
        (0..self.doom.slots.len()).filter(|&i| self.doom.slots[i].running() && self.doom.slots[i].units.iter().any(|u| units.contains(u))).collect()
    }

    /// A battle is over that killed units of `slots` ([`Self::doom_hunts_of`]), and `squad` won it: a
    /// Hero for each event cleansed so by a follower of the Order.
    pub(crate) fn doom_hunts_over(&mut self, slots: &[usize], squad: &[UnitId]) {
        for &i in slots {
            if let (DoomState::Cleansed, Some(p), true) = (self.doom.slots[i].state, self.doom.slots[i].by, self.doom.slots[i].prophesied) {
                self.prophesied_hero(p, squad);
            }
        }
    }

    /// The units that battle together with `u` where it stands, `u` the first.
    fn squad_mates(&self, u: UnitId) -> Vec<UnitId> {
        let mut out = vec![u];
        if let Some(at) = self.unit_plot_opt(u) {
            let layouts = self.squad_layouts_at(self.units[u].owner, at);
            out.extend(layouts.iter().map(|l| l.units()).find(|l| l.iter().any(|&(x, _)| x == u)).into_iter().flatten().map(|(x, _)| x).filter(|&x| x != u));
        }
        out
    }

    /// The turns of [`Self::doom_end_golden_age`]'s golden age: half of one, added to one that runs.
    pub fn doom_golden_age_turns(&self, p: PlayerId) -> i32 {
        (self.player_get_golden_age_length(p) / 2).max(1)
    }

    /// The research for ending slot `i`'s event ([`SEAL_RESEARCH`] times its place among the slots).
    pub fn doom_seal_research(&self, i: usize) -> i32 {
        let threshold = self.doom.slots[i].threshold;
        (SLOTS.iter().filter(|&&t| t <= threshold).count() as i32) * SEAL_RESEARCH
    }

    /// The research `p` gets for bringing slot `i`'s event to `state` with a unit of its own (at the
    /// site, or by the kill), and the technology it goes to: the one `p` researches, else the
    /// cheapest it can. What is over completes it and flows on. `None`: this end gives none (the
    /// last seal; a card whose breaker is rewarded otherwise), or nothing is left to research.
    pub fn doom_end_research(&self, p: PlayerId, i: usize, state: DoomState) -> Option<(TechType, i32)> {
        let (card, _) = self.doom_slot_card(i).filter(|_| self.doom.slots[i].ordinary())?;
        let gives = match state {
            DoomState::Cleansed => true,
            DoomState::Failed => card.breaks_for_research,
            _ => false,
        };
        // (A follower of the Order is paid for no seal it breaks.)
        if !gives || state == DoomState::Failed && self.player_follows_prophecy(p) || self.player_is_barbarian(p) || self.player_is_crusade_host(p) {
            return None;
        }
        let team = self.players[p].team;
        let tech = self.player_get_current_research(p).or_else(|| {
            self.d.techs.keys().filter(|&t| self.player_can_research(p, t)).min_by_key(|&t| (self.team_get_research_cost(team, t), t))
        })?;
        Some((tech, self.doom_seal_research(i)))
    }

    /// How many events ahead `p` sees (0 without a building that shows more:
    /// `BuildingInfo::doom_sight`, the Orrery of Ceridwen's 2).
    pub fn player_doom_sight(&self, p: PlayerId) -> usize {
        doom_cards::doom_sight(self, p)
    }

    // ------------------------------------------------------------------ the tally

    /// How many ordinary events have ended cleansed, and failed.
    pub fn doom_tally(&self) -> (usize, usize) {
        let n = |state| self.doom.slots.iter().filter(|s| s.ordinary() && s.state == state).count();
        (n(DoomState::Cleansed), n(DoomState::Failed))
    }

    /// The ordinary events of this game.
    pub fn doom_events(&self) -> usize {
        self.doom.slots.iter().filter(|s| s.ordinary()).count()
    }

    /// The ordinary events to cleanse before the final event: more than half of them.
    pub fn doom_needed(&self) -> usize {
        self.doom_events() / 2 + 1
    }

    /// The final event's slot.
    pub fn doom_final(&self) -> Option<usize> {
        self.doom.slots.iter().position(|s| s.threshold == FINAL && s.card.is_some())
    }

    /// Can Armageddon no longer be averted: the final event has failed, or too many others have?
    pub fn doom_locked(&self) -> bool {
        let Some(last) = self.doom_final() else { return true };
        self.doom.slots[last].state == DoomState::Failed || self.doom_events() - self.doom_tally().1 < self.doom_needed()
    }

    /// Armageddon is averted: the final event was cleansed.
    pub fn doom_averted(&self) -> bool {
        self.doom_final().is_some_and(|i| self.doom.slots[i].state == DoomState::Cleansed)
    }

    /// Every event has ended (or there are none): nothing holds the ending back at 100.
    pub fn doom_over(&self) -> bool {
        self.doom.slots.iter().all(|s| s.card.is_none() || s.ended())
    }

    /// Every event that has not ended ends in `state` without doing anything (for tests and the
    /// play stages: a game that starts at its ending).
    pub fn doom_end_quietly(&mut self, state: DoomState) {
        for s in self.doom.slots.iter_mut().filter(|s| s.card.is_some() && !s.ended()) {
            s.state = state;
            s.ends = None;
            s.acts.clear();
            s.units.clear();
            s.guards.clear();
        }
    }

    /// Puts stage `stage` of the card `key` in its slot, with `site` as its site (its feature is put
    /// there): the slot (for tests and the play stages: a game that starts with a chosen event).
    pub fn doom_put(&mut self, key: &str, stage: usize, site: PlotIdx) -> usize {
        let c = find(key).expect("a card");
        if self.doom.slots.is_empty() {
            self.doom.dealt = true;
            self.doom.slots = SLOTS.iter().map(|&threshold| DoomSlot { threshold, ..Default::default() }).collect();
        }
        let i = self.doom.slots.iter().position(|s| s.threshold == c.stages[stage]).expect("a slot");
        self.doom.slots[i] = DoomSlot { threshold: c.stages[stage], card: Some((key.to_string(), stage as u8)), site: Some(site), ..Default::default() };
        self.plot_set_improvement_type(site, self.d.ty::<ImprovementType>(c.site));
        i
    }

    // ------------------------------------------------------------------ the turn

    /// Each game turn: what is being done at the sites, the events' turns, those that start now,
    /// and the end.
    pub fn doom_do_turn(&mut self) {
        if self.is_option(GameOptionType::GAMEOPTION_NO_GLOBAL_COUNTER) {
            return;
        }
        if !self.doom.dealt {
            self.doom_deal();
        }
        let turn = self.game_turn();
        self.doom.truces.retain(|t| t.until.map_or(true, |u| u > turn));
        for i in 0..self.doom.slots.len() {
            self.doom_refresh_holders(i);
            if self.doom.slots[i].running() {
                self.doom_acts_tick(i);
            }
            if let Some((c, _)) = self.doom_slot_card(i).filter(|_| self.doom.slots[i].state != DoomState::Waiting) {
                if let Some(f) = c.turn {
                    f(self, i);
                }
            }
            let slot = &self.doom.slots[i];
            if slot.running() && slot.ends.is_some_and(|e| turn >= e) {
                self.doom_end(i, DoomState::Failed, None, None);
            }
            if self.doom.slots[i].until.is_some_and(|u| turn >= u) {
                self.doom.slots[i].until = None;
            }
        }
        let counter = self.get_global_counter();
        self.armageddon.reached |= counter >= FINAL;
        for i in 0..self.doom.slots.len() {
            let s = &self.doom.slots[i];
            if s.ordinary() && s.state == DoomState::Waiting && (counter >= s.threshold || self.armageddon.reached) {
                self.doom_start(i);
            }
        }
        if !self.armageddon.reached || !self.doom.slots.iter().all(|s| !s.ordinary() || s.ended()) {
            return;
        }
        if let Some(i) = self.doom_final().filter(|&i| self.doom.slots[i].state == DoomState::Waiting) {
            if self.doom_locked() {
                self.doom_end(i, DoomState::Failed, None, None);
            } else {
                self.doom_start(i);
            }
        }
    }

    /// Slot `i`'s event starts: everyone is told and sees the site, the units on it move off, and
    /// the card brings its guards and does what it does.
    pub fn doom_start(&mut self, i: usize) {
        let Some((c, _)) = self.doom_slot_card(i) else { return };
        let turn = self.game_turn();
        self.doom.slots[i].state = DoomState::Running;
        self.doom.slots[i].ends = Some(turn + self.doom_event_turns());
        let (threshold, seal) = (self.doom.slots[i].threshold, self.doom_seal_name(i));
        let Some(site) = self.doom.slots[i].site else { return };
        for t in self.team_ids().collect::<Vec<_>>() {
            if self.team_is_alive(t) {
                self.plot_set_revealed(site, t, true, false, None, true);
            }
        }
        let turns = self.doom_event_turns();
        let xy = self.map.xy(site);
        self.log.msg_doom(turn, Some(xy), DoomNews::Started, || format!("Armageddon {threshold}: {seal} is failing. It breaks in {turns} turns."));
        (c.start)(self, i);
        self.doom_refresh_holders(i);
        // A card that found nothing to loose cannot be cleansed by killing it.
        if c.kill && self.doom.slots[i].running() && self.doom.slots[i].units.is_empty() {
            self.doom_end(i, DoomState::Cleansed, None, None);
        }
    }

    /// Slot `i`'s event ends in `state`, by `by` (with its unit at the site, if it was ended there).
    pub(crate) fn doom_end(&mut self, i: usize, state: DoomState, by: Option<PlayerId>, unit: Option<UnitId>) {
        let Some((c, _)) = self.doom_slot_card(i) else { return };
        let locked = self.doom_locked();
        let started = self.doom.slots[i].running();
        let corruptor = by.filter(|&p| state == DoomState::Failed && self.player_can_corrupt(p));
        let prophet = by.filter(|&p| state == DoomState::Cleansed && self.doom.slots[i].ordinary() && self.player_follows_prophecy(p));
        // What the seal lets loose, for its corruption: what came out of it before, and what comes now.
        let before = corruptor.map(|_| (self.units.ids(), self.player_ids().filter(|&p| self.players[p].alive).collect::<Vec<_>>()));
        let mut released = self.doom.slots[i].units.clone();
        let slot = &mut self.doom.slots[i];
        slot.state = state;
        slot.by = by;
        slot.corrupted = corruptor.is_some();
        slot.prophesied = prophet.is_some();
        slot.ends = None;
        slot.acts.clear();
        (c.end)(self, i, unit);
        if let Some(p) = by.filter(|&p| self.doom_end_golden_age(p) == Some(state)) {
            let turns = self.doom_golden_age_turns(p);
            self.player_change_golden_age_turns(p, turns);
        }
        // A seal that the Sheaim break stays open as a gate of theirs.
        if let (DoomState::Failed, Some(p), Some(site)) = (state, by, self.doom.slots[i].site) {
            if self.player_is_sheaim(p) {
                self.open_wild_gate(p, site, crate::ffh::wild_gate::WildGateKind::Seal);
            }
        }
        if let Some((p, (tech, research))) = by.and_then(|p| Some((p, self.doom_end_research(p, i, state)?))) {
            let turn = self.game_turn();
            let name = self.d.text.get(&self.d.techs[tech].base.description).to_string();
            self.log.msg_to(turn, Audience::Players(vec![p]), || format!("You gain {research} research for {name}."));
            self.team_change_research_progress(self.players[p].team, tech, research, p);
        }
        // Guards of a site nobody took are free to roam: the Seal Guardians' join the wild faction of
        // their kind.
        for u in std::mem::take(&mut self.doom.slots[i].guards) {
            let u = if self.units.contains(u) && !self.units[u].death_delay && self.units[u].owner == self.guardian_player() {
                self.wild_unit_joins(u, self.wild_home(u))
            } else {
                u
            };
            if self.units.contains(u) && !self.units[u].death_delay && self.units[u].ai_type == Some(UnitAIType::UNITAI_CITY_DEFENSE) {
                self.unit_ai_set_unit_ai_type(u, UnitAIType::UNITAI_ATTACK);
            }
            released.push(u);
        }
        if let (Some(p), Some((units, players))) = (corruptor, before) {
            self.doom_corrupt(p, released, &units, &players, unit);
        }
        let turn = self.game_turn();
        let (name, seal) = (self.doom_slot_name(i), self.doom_seal_name(i));
        let xy = self.doom.slots[i].site.map_or((-1, -1), |q| self.map.xy(q));
        let who = by.map(|p| self.player_get_name(p));
        let last = self.doom.slots[i].threshold == FINAL;
        let news = if state == DoomState::Cleansed { DoomNews::Cleansed } else { DoomNews::Failed };
        if started {
            self.log.msg_doom(turn, Some(xy), news, || {
                match (state, who) {
                    (DoomState::Cleansed, Some(who)) => format!("{who} restored {seal}."),
                    (DoomState::Cleansed, None) => format!("The{} is restored.", &seal[3..]),
                    (_, Some(who)) if corruptor.is_some() => format!("{who} corrupted {seal}."),
                    (_, Some(who)) => format!("{who} broke {seal}."),
                    (_, None) => format!("The{} broke.", &seal[3..]),
                }
            });
        }
        if let Some(p) = prophet {
            self.player_update_prophecy(p);
            self.player_ai_make_assign_work_dirty(p);
            let (level, name) = (self.player_prophecies(p), self.d.text.get(&self.d.traits[self.d.t::<TraitType>(PROPHECY_TRAIT)].base.description).to_string());
            self.log.msg_to(turn, Audience::Players(vec![p]), || if level == 1 { format!("You gain the {name} trait.") } else { format!("{name}: {level} seals restored.") });
            if let Some(u) = unit {
                let squad = self.squad_mates(u);
                self.prophesied_hero(p, &squad);
            }
        }
        if last {
            let averted = state == DoomState::Cleansed;
            self.log.msg_doom(turn, None, news, || if averted { "Armageddon is averted.".to_string() } else { format!("{name} strikes.") });
        } else if !locked && self.doom_locked() {
            self.log.msg_doom(turn, None, DoomNews::Failed, || "Armageddon can no longer be averted.".to_string());
        }
        // Last of all, as it may move the human to another player: who broke the seal may take over the
        // civilization it brought.
        if let (DoomState::Failed, Some(p)) = (state, by) {
            if let Some(new) = crate::deck::doom_cards::seal_civ(self, i) {
                self.ev_offer_control(p, new);
            }
        }
    }

    /// The civilization player `p` is offered to play if it breaks slot `i`'s seal
    /// ([`Game::player_can_take_over`]); none for an AI.
    pub fn doom_offers_control(&self, p: PlayerId, i: usize) -> Option<CivilizationType> {
        let civ = crate::deck::doom_cards::seal_civ_type(self, i)?;
        let free = match crate::deck::doom_cards::seal_civ(self, i) {
            Some(new) => self.player_can_take_over(p, new),
            // The Court of Silk is founded as its seal breaks; the others are in the game, or gone.
            None => self.doom_slot_card(i)?.0.key == crate::deck::doom_cards::BROOD && self.player_may_change_seat(p),
        };
        free.then_some(civ)
    }

    /// What corrupting a seal adds to breaking it: what the seal let loose is mutated, and the
    /// corruptor `p` gets a Great Bard in its capital (with no city, beside `unit`). `released` came out
    /// of the seal or guarded it; so did every unit that was not among `units` (in id order) and is the
    /// wild factions' or of a civilization that was not among the living `players`.
    fn doom_corrupt(&mut self, p: PlayerId, released: Vec<UnitId>, units: &[UnitId], players: &[PlayerId], unit: Option<UnitId>) {
        let mutated = self.d.t::<PromotionType>("PROMOTION_MUTATED");
        let known: std::collections::BTreeSet<UnitId> = units.iter().copied().collect();
        let team = self.players[p].team;
        let mut out = released;
        out.extend(self.units.ids().into_iter().filter(|u| {
            let owner = self.units[*u].owner;
            !known.contains(u) && (self.player_is_barbarian(owner) || !players.contains(&owner))
        }));
        out.sort();
        out.dedup();
        for u in out {
            if self.units.contains(u) && !self.units[u].death_delay && self.unit_get_team(u) != team {
                self.unit_set_has_promotion(u, mutated, true);
            }
        }
        let capital = self.player_get_capital_city(p).map(|c| (self.cities[c].x, self.cities[c].y));
        let at = capital.or_else(|| unit.filter(|&u| self.units.contains(u)).map(|u| (self.units[u].x, self.units[u].y)));
        if let Some((x, y)) = at {
            let bard = self.d.t::<UnitType>(CORRUPTION_GIFT);
            self.player_create_great_people(p, bard, false, false, x, y);
        }
    }

    // ------------------------------------------------------------------ the sites

    /// The event that runs at `plot` (the lowest threshold of several).
    pub fn doom_event_at(&self, plot: PlotIdx) -> Option<usize> {
        self.doom.slots.iter().position(|s| s.running() && s.site == Some(plot))
    }

    /// Can `u` cleanse, defile or hold a site: a land combat unit of a civilization, no summon that
    /// vanishes, no city guard, not aboard a ship?
    pub fn unit_can_hold_site(&self, u: UnitId) -> bool {
        let unit = &self.units[u];
        !unit.death_delay
            && self.unit_get_domain_type(u) == DomainType::DOMAIN_LAND
            && self.unit_can_fight(u)
            && unit.duration == 0
            && !self.player_is_barbarian(unit.owner)
            && !self.player_is_crusade_host(unit.owner)
            && !self.unit_is_city_guard(u)
            && !self.unit_is_cargo(u)
    }

    /// The combat unit of another team that `team` sees on slot `i`'s `site`: it blocks what `team`
    /// does there. (The site's guards are the Seal Guardians', at war with everyone.)
    fn doom_blocker(&self, team: TeamId, site: PlotIdx) -> Option<UnitId> {
        self.map.plots[site].units.iter().copied().find(|&u| {
            !self.units[u].death_delay
                && self.unit_get_team(u) != team
                && self.unit_can_fight(u)
                && self.unit_get_domain_type(u) == DomainType::DOMAIN_LAND
                && self.unit_is_visible_to(u, team)
        })
    }

    /// Why `u` cannot start to cleanse (or `defile`) the event where it stands; `None` when it can.
    pub fn unit_doom_act_refusal(&self, u: UnitId, defile: bool) -> Option<DoomActRefusal> {
        let Some(site) = self.unit_plot_opt(u) else { return Some(DoomActRefusal::NoEvent) };
        let Some(i) = self.doom_event_at(site) else { return Some(DoomActRefusal::NoEvent) };
        if !self.unit_can_hold_site(u) {
            return Some(DoomActRefusal::NotCombatUnit);
        }
        if !defile && self.doom_slot_card(i).is_some_and(|(c, _)| c.kill) {
            return Some(self.doom.slots[i].units.first().map_or(DoomActRefusal::NoEvent, |&k| DoomActRefusal::KillInstead(k)));
        }
        self.doom_blocker(self.unit_get_team(u), site).map(|b| DoomActRefusal::Blocked(self.units[b].owner))
    }

    /// `u` starts to cleanse (or `defile`) the event where it stands: done after
    /// [`Game::doom_act_turns`] turns there. It has no moves left this turn, and sleeps. It takes the place of another unit
    /// of its team, and of what it was doing itself. Refused, nothing changes.
    pub fn unit_doom_act(&mut self, u: UnitId, defile: bool) -> Result<(), DoomActRefusal> {
        if let Some(r) = self.unit_doom_act_refusal(u, defile) {
            return Err(r);
        }
        let site = self.unit_plot(u);
        let i = self.doom_event_at(site).expect("an event the refusal found");
        if self.doom.slots[i].acts.iter().any(|a| a.unit == u && a.defile == defile) {
            return Ok(());
        }
        let team = self.unit_get_team(u);
        let others: Vec<SiteAct> = self.doom.slots[i].acts.iter().copied().filter(|a| self.units.contains(a.unit) && self.unit_get_team(a.unit) != team).collect();
        self.doom.slots[i].acts = others;
        let turns = self.doom_act_turns(i);
        self.doom.slots[i].acts.push(SiteAct { unit: u, defile, left: turns });
        self.unit_finish_moves(u);
        if let Some(g) = self.units[u].group {
            self.group_clear_mission_queue(g);
            self.group_set_activity_type(g, ActivityType::ACTIVITY_SLEEP);
        }
        let (turn, seal, who) = (self.game_turn(), self.doom_seal_name(i), self.player_get_name(self.units[u].owner));
        let xy = self.map.xy(site);
        let verb = match defile {
            true if self.player_can_corrupt(self.units[u].owner) => "corrupt",
            true => "break",
            false => "restore",
        };
        self.log.msg_doom(turn, Some(xy), DoomNews::Act, || format!("{who} begins to {verb} {seal}: {turns} turns."));
        Ok(())
    }

    /// What `u` is doing at a site: the slot, and the act.
    pub fn unit_doom_acting(&self, u: UnitId) -> Option<(usize, SiteAct)> {
        self.doom.slots.iter().enumerate().find_map(|(i, s)| s.acts.iter().find(|a| a.unit == u).map(|&a| (i, a)))
    }

    /// A turn of what is done at slot `i`'s site: one that is blocked is over; one that is done ends
    /// the event.
    fn doom_acts_tick(&mut self, i: usize) {
        let Some(site) = self.doom.slots[i].site else { return };
        for a in self.doom.slots[i].acts.clone() {
            let stands = self.units.contains(a.unit) && self.unit_plot_opt(a.unit) == Some(site) && self.unit_can_hold_site(a.unit);
            if !stands || self.doom_blocker(self.unit_get_team(a.unit), site).is_some() {
                self.doom_cancel_act(a.unit);
                continue;
            }
            if a.left <= 1 {
                let state = if a.defile { DoomState::Failed } else { DoomState::Cleansed };
                if let Some(g) = self.units[a.unit].group {
                    self.group_set_activity_type(g, ActivityType::ACTIVITY_AWAKE);
                }
                self.doom_end(i, state, Some(self.units[a.unit].owner), Some(a.unit));
                return;
            }
            for b in self.doom.slots[i].acts.iter_mut().filter(|b| b.unit == a.unit) {
                b.left -= 1;
            }
        }
    }

    /// What `u` does at a site is over, undone.
    fn doom_cancel_act(&mut self, u: UnitId) {
        let Some((i, a)) = self.unit_doom_acting(u) else { return };
        self.doom.slots[i].acts.retain(|b| b.unit != u);
        let (turn, seal) = (self.game_turn(), self.doom_seal_name(i));
        let who = self.units.get(u).map(|unit| unit.owner).map(|p| self.player_get_name(p)).unwrap_or_default();
        let xy = self.doom.slots[i].site.map_or((-1, -1), |q| self.map.xy(q));
        let corrupts = self.units.get(u).is_some_and(|unit| self.player_can_corrupt(unit.owner));
        let verb = match a.defile {
            true if corrupts => "corrupts",
            true => "breaks",
            false => "restores",
        };
        self.log.msg_doom(turn, Some(xy), DoomNews::Act, || format!("{who} no longer {verb} {seal}."));
    }

    /// The players who hold slot `i`'s site now: with a land combat unit on it. What a card does to
    /// a holder follows (`doom_cards::holders_changed`).
    fn doom_refresh_holders(&mut self, i: usize) {
        let s = &self.doom.slots[i];
        let Some(site) = s.site.filter(|_| s.state != DoomState::Waiting) else { return };
        let mut now: Vec<PlayerId> = self.map.plots[site].units.iter().copied().filter(|&u| self.unit_can_hold_site(u)).map(|u| self.units[u].owner).collect();
        now.sort();
        now.dedup();
        if now != self.doom.slots[i].holders {
            let was = std::mem::replace(&mut self.doom.slots[i].holders, now.clone());
            doom_cards::holders_changed(self, i, was.into_iter().chain(now).collect());
        }
    }

    /// `u` went from `from` to `to`: what it did at a site is over, and the site's holders change.
    pub(crate) fn doom_unit_moved(&mut self, u: UnitId, from: Option<PlotIdx>, to: Option<PlotIdx>) {
        if from == to {
            return;
        }
        for i in 0..self.doom.slots.len() {
            let s = &self.doom.slots[i];
            if s.site.is_some() && s.state != DoomState::Waiting && (s.site == from || s.site == to) {
                if s.site == from && s.acts.iter().any(|a| a.unit == u) {
                    self.doom_cancel_act(u);
                }
                self.doom_refresh_holders(i);
            }
        }
    }

    /// `killer` has killed `u`, which is gone only later (`unit_kill` with its delay: the killer is known
    /// only now).
    pub(crate) fn doom_unit_slain(&mut self, u: UnitId, killer: PlayerId) {
        if self.doom.slots.iter().any(|s| s.units.contains(&u)) {
            self.doom.slain.retain(|s| s.0 != u);
            self.doom.slain.push((u, killer));
        }
    }

    /// `u` dies, killed by `killer`: an event whose last unit it was is cleansed.
    pub(crate) fn doom_unit_gone(&mut self, u: UnitId, killer: Option<PlayerId>) {
        let killer = killer.or_else(|| self.doom.slain.iter().find(|s| s.0 == u).map(|s| s.1));
        self.doom.slain.retain(|s| s.0 != u);
        self.doom.leashed.retain(|&(l, _)| l != u);
        for t in self.doom.truces.iter_mut() {
            t.units.retain(|&x| x != u);
        }
        self.doom.truces.retain(|t| !t.units.is_empty());
        for i in 0..self.doom.slots.len() {
            let s = &mut self.doom.slots[i];
            s.guards.retain(|&x| x != u);
            let before = s.units.len();
            s.units.retain(|&x| x != u);
            if s.units.is_empty() && before > 0 && s.running() {
                let by = killer.filter(|&p| !self.player_is_barbarian(p));
                self.doom_end(i, DoomState::Cleansed, by, None);
            }
        }
        if let Some((i, _)) = self.unit_doom_acting(u) {
            match self.doom_successor(i, u) {
                Some(next) => self.doom.slots[i].acts.iter_mut().filter(|a| a.unit == u).for_each(|a| a.unit = next),
                None => self.doom_cancel_act(u),
            }
        }
    }

    /// Who goes on with what the dead `u` did at slot `i`'s site, with the turns it had left: another
    /// unit of its player there that could do it.
    fn doom_successor(&self, i: usize, u: UnitId) -> Option<UnitId> {
        let (owner, site) = (self.units.get(u)?.owner, self.doom.slots[i].site?);
        self.map.plots[site].units.iter().copied().find(|&o| o != u && self.units[o].owner == owner && !self.units[o].death_delay && self.unit_can_hold_site(o))
    }

    /// The wild faction the unit `u` is of when it guards no seal: by its type
    /// ([`Game::wild_player_for`]), or the Devils for one made a demon.
    fn wild_home(&self, u: UnitId) -> PlayerId {
        if self.d.ty::<PromotionType>("PROMOTION_DEMON").is_some_and(|p| self.units[u].has_promotion[p]) {
            self.devil_player()
        } else {
            self.wild_player_for(self.units[u].unit_type)
        }
    }

    /// The wild unit `u` passes to the wild faction `to`, where it stands: the unit it is then.
    pub(crate) fn wild_unit_joins(&mut self, u: UnitId, to: PlayerId) -> UnitId {
        if self.units[u].owner == to {
            return u;
        }
        let (unit_type, ai, experience) = (self.units[u].unit_type, self.units[u].ai_type, self.units[u].experience);
        let (x, y) = (self.units[u].x, self.units[u].y);
        let new = self.player_init_unit(to, unit_type, x, y, ai, None);
        self.unit_convert(new, u);
        self.unit_set_experience(new, experience, -1);
        new
    }

    /// Unit `new` takes the place of `old` with the same owner, or of another wild faction
    /// (`unit_convert`).
    pub(crate) fn doom_unit_converted(&mut self, new: UnitId, old: UnitId) {
        if self.units[new].owner != self.units[old].owner && !(self.unit_is_barbarian(new) && self.unit_is_barbarian(old)) {
            return;
        }
        let swap = |x: &mut UnitId| {
            if *x == old {
                *x = new;
            }
        };
        self.doom.leashed.iter_mut().for_each(|(x, _)| swap(x));
        self.doom.truces.iter_mut().flat_map(|t| t.units.iter_mut()).for_each(swap);
        for s in self.doom.slots.iter_mut() {
            s.units.iter_mut().chain(s.guards.iter_mut()).for_each(swap);
            s.acts.iter_mut().for_each(|a| swap(&mut a.unit));
        }
    }

    /// Does an event keep `u` out of `plot`: a truce with a player who has a city or a unit there,
    /// or a leash that does not reach it?
    pub fn doom_keeps_out(&self, u: UnitId, plot: PlotIdx) -> bool {
        if self.doom.truces.is_empty() && self.doom.leashed.is_empty() {
            return false;
        }
        if let Some(&(_, at)) = self.doom.leashed.iter().find(|&&(l, _)| l == u) {
            let ((x, y), (ax, ay)) = (self.map.xy(plot), self.map.xy(at));
            if self.plot_distance(x, y, ax, ay) > doom_cards::LEASH {
                return true;
            }
        }
        let pl = &self.map.plots[plot];
        self.doom.truces.iter().filter(|t| t.units.contains(&u)).any(|t| {
            pl.plot_city.is_some_and(|c| self.cities.contains(c) && self.cities[c].owner == t.player) || pl.units.iter().any(|&o| self.units[o].owner == t.player)
        })
    }

    /// Does `u` guard a site: it stays there? The guards of a running event; those of a civilization
    /// (the Scaled Kingdom's) for the first half of it.
    pub fn doom_unit_guards(&self, u: UnitId) -> bool {
        self.doom.slots.iter().enumerate().any(|(i, s)| {
            s.running() && s.guards.contains(&u) && (self.player_is_barbarian(self.units[u].owner) || self.doom_turns_left(i).is_some_and(|n| n * 2 > self.doom_event_turns()))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::setup::GameSetup;

    fn game() -> Game {
        let d = ffh_data::global();
        let mut g = Game::new(d, GameSetup::standard(d, 2, "WORLDSIZE_SMALL", 3));
        g.game_init();
        g
    }

    #[test]
    fn the_clock_alone_fills_the_counter_in_its_turns() {
        let mut g = game();
        let turns = g.doom_clock_turns();
        let speed = g.d.game_speeds[g.game_speed_type()].victory_delay_percent;
        assert_eq!(turns, CLOCK_TURNS * speed / 100);
        g.global_counter = 0;
        for n in 0..turns {
            g.elapsed_game_turns = n;
            g.doom_clock_tick();
            if n + 1 == turns / 2 {
                // Half the clock's turns (rounded down) is this share of 100,
                // within a point of the counter's rounding.
                let half = 100 * (turns / 2) / turns;
                assert!((g.get_global_counter() - half).abs() <= 1, "half way: {} (expected {half})", g.get_global_counter());
            }
        }
        assert_eq!(g.global_counter, g.global_counter_limit);
        assert_eq!(g.get_global_counter(), 100);
        assert!(!g.doom_clock_calc().is_empty());
    }

    #[test]
    fn every_card_has_its_text_its_site_and_ascending_slots() {
        let d = ffh_data::global();
        for c in CARDS {
            assert!(c.stages.windows(2).all(|w| w[0] < w[1]), "{}: its stages ascend", c.key);
            assert!(c.stages.iter().all(|t| SLOTS.contains(t)), "{}: every stage is a slot", c.key);
            let site = d.t::<ImprovementType>(c.site);
            assert!(d.improvements[site].unique, "{}: its site is a unique feature", c.key);
            let stages = (1..=c.stages.len()).filter(|_| c.stages.len() > 1).map(|n| format!("_{n}"));
            for part in ["", "_HELP", "_CLEANSED", "_FAILED", "_DEFILED"].into_iter().map(String::from).chain(stages) {
                let key = format!("TXT_KEY_{}{part}", c.key);
                // (Research alone needs no text of the card's.)
                assert!(d.text.get(&key) != key || part == "_DEFILED" && c.breaks_for_research, "{key}");
            }
        }
        let mut keys: Vec<&str> = CARDS.iter().map(|c| c.key).collect();
        keys.sort();
        keys.dedup();
        assert_eq!(keys.len(), CARDS.len(), "card keys are unique");
    }

    #[test]
    fn a_new_game_has_eight_events_and_the_final_one_each_with_its_feature_on_the_map() {
        let g = game();
        let d = g.d;
        assert!(g.doom.dealt);
        assert_eq!(g.doom.slots.iter().map(|s| s.threshold).collect::<Vec<_>>(), SLOTS);
        for (i, s) in g.doom.slots.iter().enumerate() {
            let (c, stage) = g.doom_slot_card(i).expect("every slot has an event");
            assert_eq!(c.stages[stage], s.threshold);
            assert_eq!(s.state, DoomState::Waiting);
            let site = s.site.expect("a site");
            assert_eq!(g.map.plots[site].improvement_type, d.ty::<ImprovementType>(c.site), "{}", c.key);
            // Every stage of the card is dealt.
            assert!((0..c.stages.len()).all(|k| g.doom_slot_of(c.key, k).is_some()));
        }
        assert_eq!((g.doom_events(), g.doom_needed()), (8, 5));
        // The features once each, the events' among them.
        for imp in d.improvements.keys().filter(|&i| d.improvements[i].unique) {
            assert!(g.map.plot_ids().filter(|&q| g.map.plots[q].improvement_type == Some(imp)).count() <= 1, "{}", d.type_name(imp));
        }
    }

    #[test]
    fn without_barbarians_their_events_are_left_out_and_the_bar_falls() {
        let d = ffh_data::global();
        let mut setup = GameSetup::standard(d, 2, "WORLDSIZE_SMALL", 3);
        setup.options[GameOptionType::GAMEOPTION_NO_BARBARIANS] = true;
        setup.options[GameOptionType::GAMEOPTION_NO_UNIQUE_IMPROVEMENTS] = true;
        let mut g = Game::new(d, setup);
        g.game_init();
        assert!(g.doom.slots.iter().any(|s| s.card.is_none()), "20 has the lairs alone");
        assert!(g.doom_final().is_some());
        assert_eq!(g.doom_needed(), g.doom_events() / 2 + 1);
        // No feature but the events' own.
        let sites: Vec<PlotIdx> = g.doom.slots.iter().filter_map(|s| s.site).collect();
        let mut others = g.map.plot_ids().filter(|&q| g.map.plots[q].improvement_type.is_some_and(|i| d.improvements[i].unique) && !sites.contains(&q));
        assert_eq!(others.next(), None);
    }

    #[test]
    fn the_elohim_know_every_event_and_the_others_what_has_started() {
        let mut g = game();
        let (p0, p1) = (PlayerId(0), PlayerId(1));
        g.setup.players[p0.idx()].civ = Some(g.d.t::<CivilizationType>("CIVILIZATION_ELOHIM"));
        g.setup.players[p1.idx()].civ = Some(g.d.t::<CivilizationType>("CIVILIZATION_BANNOR"));
        assert!((0..9).all(|i| g.doom_slot_known(p0, i) && !g.doom_slot_known(p1, i)));
        g.global_counter = g.global_counter_limit * 25 / 100;
        g.doom_do_turn();
        assert!(g.doom.slots[0].running() && g.doom_slot_known(p1, 0) && !g.doom_slot_known(p1, 1));
        let team = g.players[p1].team;
        assert!(g.map.plots[g.doom.slots[0].site.unwrap()].revealed[team]);
    }

    /// Blight, begun at a land tile with nothing around it to disturb it: the slot and the site.
    fn blight(g: &mut Game) -> (usize, PlotIdx) {
        let site = g.map.plot_ids().filter(|&q| !g.plot_is_water(q) && !g.plot_is_impassable(q) && g.map.plots[q].units.is_empty() && g.map.plots[q].plot_city.is_none()).last().unwrap();
        let i = g.doom_put("DOOM_BLIGHT", 0, site);
        g.doom_start(i);
        for u in std::mem::take(&mut g.doom.slots[i].guards) {
            g.unit_kill(u, false, None);
        }
        (i, site)
    }

    fn warrior(g: &mut Game, p: PlayerId, at: PlotIdx) -> UnitId {
        let (x, y) = g.map.xy(at);
        g.player_init_unit(p, g.d.t::<UnitType>("UNIT_WARRIOR"), x, y, None, None)
    }

    #[test]
    fn a_unit_that_stands_three_turns_on_the_site_cleanses_or_defiles_it() {
        for defile in [false, true] {
            let mut g = game();
            g.global_counter = 0;
            let (i, site) = blight(&mut g);
            let p = PlayerId(0);
            let u = warrior(&mut g, p, site);
            assert_eq!(g.doom.slots[i].holders, [p]);
            assert_eq!(g.unit_doom_act(u, defile), Ok(()));
            assert!(!g.unit_can_move(u), "it stays this turn");
            for left in (1..=ACT_TURNS).rev() {
                assert_eq!(g.unit_doom_acting(u).map(|(j, a)| (j, a.defile, a.left)), Some((i, defile, left)));
                g.doom_do_turn();
            }
            let s = &g.doom.slots[i];
            assert_eq!(s.state, if defile { DoomState::Failed } else { DoomState::Cleansed });
            assert_eq!(s.by, Some(p));
            assert!(s.acts.is_empty());
            assert_eq!(g.doom_tally(), if defile { (0, 1) } else { (1, 0) });
            assert_eq!(g.unit_doom_act(u, false), Err(DoomActRefusal::NoEvent));
        }
    }

    /// The final event takes longer, by the game's speed; the others take as long at every speed.
    #[test]
    fn the_last_seal_takes_longer() {
        let mut g = game();
        let last = g.doom.slots.len() - 1;
        let mut last_turns = |speed: &str| {
            g.setup.game_speed = g.d.t(speed);
            assert_eq!(g.doom_act_turns(0), ACT_TURNS);
            assert!(g.doom_act_turns(last) * 2 < g.doom_event_turns(), "time left to win the site");
            g.doom_act_turns(last)
        };
        assert_eq!(last_turns("GAMESPEED_NORMAL"), FINAL_ACT_TURNS);
        assert_eq!(last_turns("GAMESPEED_QUICK"), 6);
    }

    /// The unit at work dies: another of its player there goes on with the turns left; with none, it
    /// is over.
    #[test]
    fn another_unit_there_goes_on_when_the_one_at_work_dies() {
        let mut g = game();
        g.global_counter = 0;
        let (i, site) = blight(&mut g);
        let p = PlayerId(0);
        let (u, next) = (warrior(&mut g, p, site), warrior(&mut g, p, site));
        g.unit_doom_act(u, false).unwrap();
        g.doom_do_turn();
        g.unit_kill(u, false, None);
        assert_eq!(g.unit_doom_acting(next).map(|(j, a)| (j, a.defile, a.left)), Some((i, false, ACT_TURNS - 1)));
        g.unit_kill(next, false, None);
        assert!(g.doom.slots[i].acts.is_empty() && g.doom.slots[i].running());
    }

    #[test]
    fn who_strives_for_the_seals_gets_half_a_golden_age() {
        for (civ, state, by, golden) in [
            ("CIVILIZATION_ELOHIM", DoomState::Cleansed, 0, true),
            ("CIVILIZATION_ELOHIM", DoomState::Failed, 0, false),
            ("CIVILIZATION_ELOHIM", DoomState::Cleansed, 1, false),
            ("CIVILIZATION_SHEAIM", DoomState::Failed, 0, true),
            ("CIVILIZATION_SHEAIM", DoomState::Failed, 1, false),
            ("CIVILIZATION_SHEAIM", DoomState::Cleansed, 0, false),
            ("CIVILIZATION_INFERNAL", DoomState::Failed, 0, true),
            ("CIVILIZATION_INFERNAL", DoomState::Cleansed, 0, false),
            ("CIVILIZATION_BANNOR", DoomState::Cleansed, 0, false),
            ("CIVILIZATION_BANNOR", DoomState::Failed, 0, false),
        ] {
            let mut g = game();
            let (i, _) = blight(&mut g);
            g.setup.players[0].civ = g.d.ty::<CivilizationType>(civ);
            g.setup.players[1].civ = g.d.ty::<CivilizationType>("CIVILIZATION_BANNOR");
            g.doom_end(i, state, Some(PlayerId(by)), None);
            let turns = if golden { g.player_get_golden_age_length(PlayerId(0)) / 2 } else { 0 };
            assert_eq!(g.players[PlayerId(0)].golden_age_turns, turns, "{civ} {state:?} {by}");
        }
    }

    /// Player `p` takes up religion `name` (or none).
    fn follow(g: &mut Game, p: PlayerId, name: Option<&str>) {
        g.players[p].state_religion_count = g.players[p].state_religion_count.max(1);
        let religion = name.map(|n| g.d.t::<ReligionType>(n));
        g.player_set_last_state_religion(p, religion);
    }

    /// A seal running somewhere, in the slot at `threshold`, its guards gone.
    fn another_seal(g: &mut Game, threshold: i32, site: PlotIdx) -> usize {
        let i = g.doom.slots.iter().position(|s| s.threshold == threshold).unwrap();
        g.doom.slots[i] = DoomSlot { threshold, card: Some(("DOOM_BLIGHT".to_string(), 0)), site: Some(site), state: DoomState::Running, ends: Some(1000), ..Default::default() };
        i
    }

    #[test]
    fn a_seal_restored_for_the_order_makes_prophesied_heroes() {
        let mut g = game();
        let d = g.d;
        let (p, other) = (PlayerId(0), PlayerId(1));
        let (t, slaying) = (d.t::<TraitType>(PROPHECY_TRAIT), d.t::<PromotionType>("PROMOTION_DEMON_SLAYING"));
        let (i, site) = blight(&mut g);
        let (x, y) = g.map.xy(site);
        let old = warrior(&mut g, p, site);
        let worker = g.player_init_unit(p, d.t::<UnitType>("UNIT_WORKER"), x, y, None, None);
        // Without the Order, a seal is a seal.
        g.doom_end(i, DoomState::Cleansed, Some(p), None);
        assert!(!g.players[p].traits[t] && g.player_prophecies(p) == 0);
        follow(&mut g, p, Some(PROPHECY_RELIGION));
        assert!(!g.players[p].traits[t], "one restored before counts for nothing");

        let i = another_seal(&mut g, 40, site);
        g.doom_end(i, DoomState::Cleansed, Some(p), None);
        assert!(g.players[p].traits[t] && !g.players[other].traits[t]);
        assert_eq!((g.player_prophecies(p), g.player_seal_happiness(p), g.player_seal_happiness(other)), (1, 1, 0));
        let new = warrior(&mut g, p, site);
        let theirs = warrior(&mut g, other, site);
        assert!([old, new].iter().all(|&u| g.units[u].has_promotion[slaying]) && ![worker, theirs].iter().any(|&u| g.units[u].has_promotion[slaying]));

        // Each seal after that raises the happiness of its cities.
        let c = g.player_init_city(p, x, y, true, true);
        let before = g.city_happy_level(c);
        let i = another_seal(&mut g, 50, site);
        g.doom_end(i, DoomState::Cleansed, Some(p), None);
        assert_eq!((g.player_seal_happiness(p), g.city_happy_level(c)), (2, before + 1));

        // It stops with another religion, and comes back with the Order.
        follow(&mut g, p, Some("RELIGION_RUNES_OF_KILMORPH"));
        let late = warrior(&mut g, p, site);
        assert!(!g.players[p].traits[t] && g.player_seal_happiness(p) == 0 && !g.units[late].has_promotion[slaying]);
        follow(&mut g, p, Some(PROPHECY_RELIGION));
        assert!(g.players[p].traits[t] && g.player_seal_happiness(p) == 2 && g.units[late].has_promotion[slaying]);
        // So with the civic that allows none.
        g.player_change_state_religion_count(p, -g.players[p].state_religion_count);
        assert!(!g.players[p].traits[t]);
    }

    #[test]
    fn a_follower_of_the_order_gets_no_research_for_a_broken_seal() {
        let mut g = game();
        let site = blight(&mut g).1;
        let i = g.doom_put("DOOM_WILD_AWAKENS", 0, site);
        g.doom_start(i);
        let p = PlayerId(0);
        g.players[p].research_queue = vec![g.d.t::<TechType>("TECH_SORCERY")];
        assert!(g.doom_end_research(p, i, DoomState::Failed).is_some());
        follow(&mut g, p, Some(PROPHECY_RELIGION));
        assert!(g.doom_end_research(p, i, DoomState::Failed).is_none() && g.doom_end_research(p, i, DoomState::Cleansed).is_some());
        assert_eq!(g.doom_stake(p), Some(DoomState::Cleansed));
    }

    #[test]
    fn the_most_experienced_of_the_squad_becomes_a_hero() {
        for order in [true, false] {
            let mut g = game();
            g.global_counter = 0;
            let p = PlayerId(0);
            g.setup.players[0].civ = g.d.ty::<CivilizationType>("CIVILIZATION_BANNOR");
            let (i, site) = blight(&mut g);
            let squad: Vec<UnitId> = [3, 9, 6].iter().map(|&xp| {
                let u = warrior(&mut g, p, site);
                g.units[u].experience = xp;
                u
            }).collect();
            g.player_army_sync(p);
            let first = g.units[squad[0]].army.unwrap();
            g.army_join(p, &squad[1..], first).unwrap();
            g.player_squad_sync(p);
            let layouts = g.squad_layouts_at(p, site);
            assert!(layouts.iter().any(|l| squad.iter().all(|&u| l.cell_of(u).is_some())), "one squad");
            follow(&mut g, p, order.then_some(PROPHECY_RELIGION));
            g.unit_doom_act(squad[0], false).unwrap();
            for _ in 0..ACT_TURNS {
                g.doom_do_turn();
            }
            assert_eq!(g.doom.slots[i].state, DoomState::Cleansed);
            assert_eq!(squad.iter().map(|&u| g.unit_is_hero(u)).collect::<Vec<_>>(), [false, order, false]);
            if order {
                // The next time it is the best of those who are none.
                g.prophesied_hero(p, &squad);
                assert!(g.unit_is_hero(squad[2]) && !g.unit_is_hero(squad[0]));
            }
        }
    }

    /// A unit's death with a delay names its killer only at first: the event it ends is still the
    /// killer's.
    #[test]
    fn a_seal_restored_by_a_delayed_death_is_the_killers() {
        let mut g = game();
        let site = blight(&mut g).1;
        let i = g.doom_put("DOOM_FOUR_HORSEMEN", 0, site);
        g.doom_start(i);
        let rider = g.doom.slots[i].units[0];
        let max = g.unit_max_hit_points(rider);
        g.unit_set_damage(rider, max, Some(PlayerId(1)));
        assert!(g.doom.slots[i].running());
        assert!(g.unit_do_delayed_death(rider));
        assert_eq!((g.doom.slots[i].state, g.doom.slots[i].by), (DoomState::Cleansed, Some(PlayerId(1))));
        assert!(g.doom.slain.is_empty());
    }

    #[test]
    fn who_restores_or_breaks_a_seal_gets_research() {
        let p = PlayerId(0);
        for (key, state, by, want) in [
            ("DOOM_BLIGHT", DoomState::Cleansed, Some(p), 200),
            ("DOOM_BLIGHT", DoomState::Failed, Some(p), 0),
            ("DOOM_WILD_AWAKENS", DoomState::Failed, Some(p), 100),
            ("DOOM_WILD_AWAKENS", DoomState::Failed, None, 0),
            ("DOOM_FOUR_HORSEMEN", DoomState::Cleansed, Some(p), 300),
            ("DOOM_FOUR_HORSEMEN", DoomState::Failed, Some(p), 300),
            ("DOOM_APOCALYPSE", DoomState::Failed, Some(p), 0),
        ] {
            let mut g = game();
            let site = blight(&mut g).1;
            let i = g.doom_put(key, 0, site);
            g.doom_start(i);
            let team = g.players[p].team;
            let tech = g.d.t::<TechType>("TECH_SORCERY");
            g.players[p].research_queue = vec![tech];
            let before = g.team_get_research_progress(team, Some(tech));
            g.doom_end(i, state, by, None);
            assert_eq!(g.team_get_research_progress(team, Some(tech)) - before, want, "{key} {state:?} {by:?}");
        }
    }

    #[test]
    fn leaving_the_site_or_another_civilizations_unit_on_it_stops_the_act() {
        let mut g = game();
        g.global_counter = 0;
        let (i, site) = blight(&mut g);
        let (p0, p1) = (PlayerId(0), PlayerId(1));
        let u = warrior(&mut g, p0, site);
        let (sx, sy) = g.map.xy(site);
        g.unit_doom_act(u, false).unwrap();
        // It leaves.
        let away = g.map.plot_ids().find(|&q| q != site && !g.plot_is_water(q) && !g.plot_is_impassable(q) && g.map.plots[q].units.is_empty()).unwrap();
        let (ax, ay) = g.map.xy(away);
        g.unit_set_xy(u, ax, ay, false);
        assert!(g.unit_doom_acting(u).is_none() && g.doom.slots[i].holders.is_empty());
        // Another civilization's unit blocks it.
        g.unit_set_xy(u, sx, sy, false);
        g.unit_doom_act(u, false).unwrap();
        let v = warrior(&mut g, p1, site);
        assert_eq!(g.doom.slots[i].holders, [p0, p1]);
        assert_eq!(g.unit_doom_act_refusal(v, true), Some(DoomActRefusal::Blocked(p0)));
        g.doom_do_turn();
        assert!(g.unit_doom_acting(u).is_none() && g.doom.slots[i].running());
        // A worker does nothing at a site.
        g.unit_kill(v, false, None);
        let worker = g.player_init_unit(p0, g.d.t::<UnitType>("UNIT_WORKER"), sx, sy, None, None);
        assert_eq!(g.unit_doom_act_refusal(worker, false), Some(DoomActRefusal::NotCombatUnit));
    }

    #[test]
    fn an_event_nobody_ends_fails_when_its_turns_run_out() {
        let mut g = game();
        g.global_counter = 0;
        let (i, _) = blight(&mut g);
        for left in (1..=g.doom_event_turns() + 1).rev() {
            assert!(g.doom.slots[i].running());
            assert_eq!(g.doom_turns_left(i), Some(left));
            g.doom_do_turn();
            g.elapsed_game_turns += 1;
            g.set_game_turn(g.game_turn() + 1);
        }
        assert_eq!((g.doom.slots[i].state, g.doom.slots[i].by), (DoomState::Failed, None));
    }

    /// Ends the ordinary events: the first `cleansed` cleansed, the others failed, nothing done.
    fn tally(g: &mut Game, cleansed: usize) {
        for (n, s) in g.doom.slots.iter_mut().filter(|s| s.threshold < FINAL).enumerate() {
            s.state = if n < cleansed { DoomState::Cleansed } else { DoomState::Failed };
        }
    }

    #[test]
    fn five_of_eight_open_the_final_event_and_four_failures_lock_armageddon_in() {
        // Four: the Apocalypse strikes at 100, and nothing holds the ending back.
        let mut g = game();
        tally(&mut g, 4);
        assert!(g.doom_locked());
        g.global_counter = g.global_counter_limit;
        g.doom_do_turn();
        let last = g.doom_final().unwrap();
        assert_eq!(g.doom.slots[last].state, DoomState::Failed);
        assert!(g.armageddon.reached && g.doom_over() && !g.doom_averted());
        // Five: the final event starts, at 100 and not before.
        let mut g = game();
        tally(&mut g, 5);
        assert!(!g.doom_locked());
        g.global_counter = g.global_counter_limit * 95 / 100;
        g.doom_do_turn();
        assert_eq!(g.doom.slots[last].state, DoomState::Waiting);
        g.global_counter = g.global_counter_limit;
        // It waits for an event that still runs.
        g.doom.slots[7].state = DoomState::Running;
        g.doom.slots[7].ends = Some(g.game_turn() + 5);
        g.doom_do_turn();
        assert_eq!(g.doom.slots[last].state, DoomState::Waiting);
        g.doom.slots[7].state = DoomState::Cleansed;
        g.doom_do_turn();
        assert!(g.doom.slots[last].running() && !g.doom_over());
        assert!(g.doom.slots[last].guards.len() >= 2);
        g.doom_end(last, DoomState::Cleansed, Some(PlayerId(0)), None);
        assert!(g.doom_averted() && g.doom_over());
    }

    /// A follower of the Octopus Overlords that knows Message from the Deep.
    fn cultist(g: &mut Game, p: PlayerId) {
        let (religion, tech) = (g.d.t::<ReligionType>(CORRUPTION_RELIGION), g.d.t::<TechType>(CORRUPTION_TECH));
        g.players[p].last_state_religion = Some(religion);
        let t = g.players[p].team;
        g.team_set_has_tech(t, tech, true, Some(p), false, false);
        let (x, y) = g.players[p].units.iter().map(|&u| (g.units[u].x, g.units[u].y)).next().unwrap();
        g.player_init_city(p, x, y, true, true);
    }

    fn bards(g: &Game, p: PlayerId) -> usize {
        let bard = g.d.t::<UnitType>(CORRUPTION_GIFT);
        g.players[p].units.iter().filter(|&&u| g.units[u].unit_type == bard).count()
    }

    #[test]
    fn corrupting_takes_both_the_religion_and_its_technology() {
        let mut g = game();
        let p = PlayerId(0);
        let t = g.players[p].team;
        let (religion, tech) = (g.d.t::<ReligionType>(CORRUPTION_RELIGION), g.d.t::<TechType>(CORRUPTION_TECH));
        assert!(!g.player_can_corrupt(p));
        g.players[p].last_state_religion = Some(religion);
        assert!(!g.player_can_corrupt(p), "the technology is missing");
        g.team_set_has_tech(t, tech, true, Some(p), false, false);
        assert!(g.player_can_corrupt(p));
        g.players[p].last_state_religion = None;
        assert!(!g.player_can_corrupt(p), "the religion is missing");
    }

    /// Corrupting is breaking, and more: the same state, breaker and tally; what the seal let loose is
    /// mutated, and the corruptor gets a Great Bard. Broken by another, or by its turns, it is neither.
    #[test]
    fn a_corrupted_seal_is_a_broken_one_with_mutants_and_a_great_bard() {
        let (p0, p1) = (PlayerId(0), PlayerId(1));
        for by in [Some(p0), Some(p1), None] {
            let mut g = game();
            cultist(&mut g, p0);
            let mutated = g.d.t::<PromotionType>("PROMOTION_MUTATED");
            let i = g.doom.slots.iter().position(|s| s.threshold == 30).unwrap();
            let site = g.doom.slots[i].site.unwrap();
            let i = g.doom_put("DOOM_BLIGHT", 0, site);
            g.doom_start(i);
            assert_eq!(g.doom.slots[i].guards.len(), 3);
            let old: Vec<UnitId> = g.units.ids();
            let ours = g.players[p0].units.clone();
            let before = bards(&g, p0);
            g.doom_end(i, DoomState::Failed, by, None);
            let corrupted = by == Some(p0);
            assert_eq!((g.doom.slots[i].state, g.doom.slots[i].by, g.doom.slots[i].corrupted), (DoomState::Failed, by, corrupted));
            assert_eq!((g.doom_corrupted(), g.doom_tally().1), (usize::from(corrupted), 1));
            assert_eq!(bards(&g, p0) - before, usize::from(corrupted));
            assert_eq!(bards(&g, p1), 0);
            let corpse = g.d.t::<UnitType>("UNIT_DISEASED_CORPSE");
            let loose: Vec<UnitId> = g.units.ids().into_iter().filter(|&u| !old.contains(&u) && g.units[u].unit_type == corpse).collect();
            assert_eq!(loose.len(), 3, "the guards roam");
            assert!(loose.iter().all(|&u| g.units[u].has_promotion[mutated] == corrupted));
            assert!(ours.iter().all(|&u| !g.units[u].has_promotion[mutated]), "not the corruptor's own");
        }
    }

    /// Every card can be corrupted, the last seal too: each gives the Bard, and its units still there
    /// are mutated.
    #[test]
    fn every_seal_can_be_corrupted() {
        let p = PlayerId(0);
        let mutated = ffh_data::global().t::<PromotionType>("PROMOTION_MUTATED");
        let mut skipped = Vec::new();
        for c in CARDS {
            let mut g = game();
            cultist(&mut g, p);
            let i = (0..SLOTS.len()).find(|&i| SLOTS[i] == c.stages[0]).unwrap();
            let site = g.doom.slots[i].site.unwrap();
            let i = g.doom_put(c.key, 0, site);
            g.doom_start(i);
            if !g.doom.slots[i].running() {
                skipped.push(c.key);
                continue;
            }
            let units = g.doom.slots[i].units.clone();
            let before = bards(&g, p);
            g.doom_end(i, DoomState::Failed, Some(p), None);
            assert_eq!(bards(&g, p) - before, 1, "{}", c.key);
            assert!(units.iter().filter(|&&u| g.units.contains(u) && !g.units[u].death_delay).all(|&u| g.units[u].has_promotion[mutated]), "{}", c.key);
        }
        println!("not started in this game: {skipped:?} of {}", CARDS.len());
        assert!(skipped.len() * 4 < CARDS.len(), "{skipped:?}");
    }
}
