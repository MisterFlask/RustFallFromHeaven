//! Victory planner (victory-pursuit): what this player works toward, and a rival about to win.
//!
//! Two kinds of goal:
//! - **Victories** the rules decide before the counter reaches 100 (`CvGame::testVictory`,
//!   `victories.jsonc`): **domination** (the team's share of the land at
//!   `getAdjustedLandPercent`, 78% - 2 per civ team ever alive, at least 51%, and of the people
//!   25 points above the runner-up's) and **conquest** (no other civ team, not our vassal, has a
//!   city). Score and time are not pursued.
//! - **A lifeboat of our own** for the Armageddon ending (docs/ARMAGEDDON_ENDING.md), prepared
//!   when it is within reach ([`prep_races`]): the **Tower of Mastery** (two of the Towers of
//!   Alteration, Divination, Necromancy and the Elements, each needing two of its four mana
//!   spheres -- Divination three --, then the Tower itself at Arcane Lore); the final **Altar of the Luonnotar** (two
//!   stages a Great Prophet makes, [`altar_work`], then the final altar built at Righteousness);
//!   the **most cultured city** when the counter reaches 100 ([`culture_bid`]). Only a
//!   civilization that can win by holding a lifeboat prepares one, and one is enough.
//!
//! Every estimate is a pure function of the game state (no cache, nothing remembered), cheap:
//! O(cities + techs) per civ. [`plan`] picks, from turn ~200 of 690 (scaled to the game's
//! length) or when we lead the world clearly, the goal with the fewest estimated turns left that
//! fits in the turns the game has left; and names a rival whose own victory is near (and nearer
//! than ours).

use std::sync::OnceLock;

use ffh_core::game::Game;
use ffh_core::ids::*;
use ffh_core::player::grand_plan::Route;
use ffh_data::*;

/// A victory condition the AI can pursue.
#[derive(Copy, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Goal {
    Tower,
    Culture,
    Domination,
    Conquest,
    Altar,
    /// The Armageddon ending (`ending.rs`): a lifeboat held, or a holder's to take or raze.
    Lifeboat,
}

/// A condition and the estimated turns until a civ fulfils it.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct Race {
    pub goal: Goal,
    pub eta: i32,
}

/// What a player pursues, and the rival it must stop.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub struct Plan {
    pub ours: Option<Race>,
    pub rival: Option<(PlayerId, Race)>,
}

/// Is the plan a lifeboat of our own being prepared (the Tower, the Altar, the culture lifeboat)?
pub fn prepares(plan: &Plan) -> bool {
    matches!(plan.goal(), Some(Goal::Tower | Goal::Altar | Goal::Culture))
}

impl Plan {
    pub fn goal(&self) -> Option<Goal> {
        self.ours.map(|r| r.goal)
    }
}

/// Static data: victory types, the towers' and the Altar's building classes, the culture
/// lifeboat's level.
pub struct Statics {
    pub domination: Option<VictoryType>,
    pub conquest: Option<VictoryType>,
    /// The lesser towers' building classes, then the Tower of Mastery's own.
    pub tower_classes: Vec<BuildingClassType>,
    /// How many of the lesser towers the Tower of Mastery needs (two of the four).
    pub towers_needed: usize,
    /// The class of the Tower of Mastery itself.
    pub mastery: Option<BuildingClassType>,
    /// The altar stages, first to final (the final one is the lifeboat wonder).
    pub altar_stages: Vec<BuildingClassType>,
    /// The culture level the culture lifeboat needs (`armageddon::CULTURE_LIFEBOAT_LEVEL`).
    pub lifeboat_level: Option<CultureLevelType>,
    pub culture_process: Option<ProcessType>,
    /// The technologies that let production be turned to culture and the culture slider be set
    /// (Drama).
    pub culture_techs: Vec<TechType>,
    /// The legacy placement template.
    pub raw_mana: Option<BonusType>,
}

fn build_statics(d: &GameData) -> Statics {
    let mastery = ffh_core::armageddon::mastery_building(d).and_then(|b| d.buildings[b].building_class_type);
    let mut tower_classes: Vec<BuildingClassType> = Vec::new();
    if let Some(m) = mastery {
        tower_classes.extend(ffh_core::armageddon::mastery_towers(d));
        tower_classes.push(m);
    }
    let culture_process = d.ty::<ProcessType>("PROCESS_CULTURE");
    let mut culture_techs: Vec<TechType> = culture_process.and_then(|pr| d.processes[pr].tech_prereq).into_iter().collect();
    culture_techs.extend(d.techs.keys().filter(|&t| d.techs[t].commerce_flexible[CommerceType::COMMERCE_CULTURE.idx()]));
    culture_techs.sort_unstable();
    culture_techs.dedup();
    Statics {
        domination: d.ty::<VictoryType>("VICTORY_DOMINATION"),
        conquest: d.ty::<VictoryType>("VICTORY_CONQUEST"),
        tower_classes,
        towers_needed: ffh_core::armageddon::mastery_towers_needed(d),
        mastery,
        altar_stages: ffh_core::armageddon::altar_stages(d),
        lifeboat_level: d.ty::<CultureLevelType>(ffh_core::armageddon::CULTURE_LIFEBOAT_LEVEL),
        culture_process,
        culture_techs,
        raw_mana: d.ty::<BonusType>("BONUS_MANA"),
    }
}

pub fn statics(d: &GameData) -> &'static Statics {
    static S: OnceLock<Statics> = OnceLock::new();
    S.get_or_init(|| build_statics(d))
}

/// Estimates beyond this many turns count as out of reach.
const FAR: i32 = 10_000;

/// Game turns left before the time limit (`FAR` without one).
pub fn turns_left(g: &Game) -> i32 {
    if let Some(left) = g.armageddon_turns_left() {
        left
    } else if g.max_turns() > 0 {
        (g.max_turns() - g.elapsed_game_turns).max(0)
    } else {
        FAR
    }
}

/// The turn (at this game's length) from which every civ plans for a victory: 200 of 690 at
/// normal speed.
pub fn start_turn(g: &Game) -> i32 {
    let end = if g.max_turns() > 0 { g.max_turns() } else { g.estimate_end_turn };
    (end.max(1) * 200 / 690).max(1)
}

// ----------------------------------------------------------------------------
// A lifeboat of our own: who prepares one, and by when
// ----------------------------------------------------------------------------

/// A lifeboat wonder must stand this many turns before the timer runs out.
const PREP_MARGIN: i32 = 5;

/// Turns until the counter reaches 100 by the doom clock alone: an upper bound, since cards,
/// rituals and wonders raise it too. 0 once it has.
pub fn turns_to_100(g: &Game) -> i32 {
    if g.armageddon_began() {
        return 0;
    }
    let limit = g.global_counter_limit.max(1) as i64;
    ((limit - g.global_counter as i64).max(0) * g.doom_clock_turns() as i64 / limit) as i32
}

/// Turns we count on before the counter reaches 100: a third of the clock's (24 Quick games,
/// every twentieth turn from 140 to 220: the turns it really took were 0.26 to 0.36 of the
/// clock's at the median, 0.44 to 0.49 from turn 60 to 100). It was half while the clock ran twice
/// as fast (0.50 to 0.64); counted too long, a culture bid finds itself short at 100.
/// Checked again once most other sources were cut (2027-01-02, docs/COUNTER_SOURCES.md): 0.24 to 0.49.
pub fn turns_to_100_likely(g: &Game) -> i32 {
    turns_to_100(g) / 3
}

/// Turns left to finish a lifeboat wonder: the timer's once it runs, else the turns we count on
/// before 100 and the whole timer (a wonder finished during the timer is a lifeboat at once).
pub fn prep_turns(g: &Game) -> i32 {
    g.armageddon_turns_left().unwrap_or_else(|| turns_to_100_likely(g) + g.armageddon_timer_turns())
}

/// Does `p`'s team have a lifeboat of its own already: a city of the team with a lifeboat
/// wonder, or (once the counter is at 100) any lifeboat; or the Endless Winter, which wins alone.
pub fn has_lifeboat(g: &Game, p: PlayerId) -> bool {
    let team = g.players[p].team;
    if g.winter_holder() == Some(team) {
        return true;
    }
    g.civ_player_ids().filter(|&q| g.players[q].team == team).any(|q| g.players[q].cities.iter().any(|&c| g.city_is_lifeboat_site(c)))
}

/// Does `p` prepare a lifeboat of its own: it can win by holding one (not the demonic side
/// alone, not a vassal), the counter can rise, and its team has none yet (one is enough: every
/// further one is another city the others come for).
pub fn can_prepare(g: &Game, p: PlayerId) -> bool {
    let pl = &g.players[p];
    pl.alive
        && !g.player_is_barbarian(p)
        && !pl.cities.is_empty()
        && !g.is_option(GameOptionType::GAMEOPTION_NO_GLOBAL_COUNTER)
        && g.player_sides(p).mortal
        && !g.team_is_a_vassal(pl.team)
        && !has_lifeboat(g, p)
        // (Each raises the counter by 20, which the turn limit's winners hold down.)
        && (g.armageddon_began() || !matches!(crate::grand_plan::route(g, p), Route::HoldBack | Route::Outlast))
}

// ----------------------------------------------------------------------------
// Technology paths
// ----------------------------------------------------------------------------

/// Technologies `team` lacks for `targets`, prerequisites included (every AND prerequisite; of
/// the OR prerequisites none when one is known, else the cheapest), deduplicated.
pub fn tech_path(g: &Game, team: TeamId, targets: &[TechType]) -> Vec<TechType> {
    let mut out: Vec<TechType> = Vec::new();
    let mut stack: Vec<TechType> = targets.to_vec();
    while let Some(t) = stack.pop() {
        if g.team_is_has_tech(team, Some(t)) || out.contains(&t) {
            continue;
        }
        out.push(t);
        let info = &g.d.techs[t];
        stack.extend(info.prereq_and_techs.iter().copied());
        if !info.prereq_or_techs.is_empty() && !info.prereq_or_techs.iter().any(|&o| g.team_is_has_tech(team, Some(o)) || out.contains(&o)) {
            if let Some(&o) = info.prereq_or_techs.iter().min_by_key(|&&o| (g.team_get_research_left(team, o), o)) {
                stack.push(o);
            }
        }
    }
    out
}

fn beakers(g: &Game, team: TeamId, techs: &[TechType]) -> i64 {
    techs.iter().map(|&t| g.team_get_research_left(team, t).max(0) as i64).sum()
}

/// Techs a building needs.
fn building_techs(info: &BuildingInfo) -> Vec<TechType> {
    let mut v: Vec<TechType> = info.prereq_and_tech.into_iter().collect();
    v.extend(info.prereq_and_techs.iter().flatten().copied());
    v
}

/// Turns `p` takes to research `techs` one after the other at its research of today, each at
/// its own rate (a technology other civilizations know is researched faster: read off the
/// technology being researched now, the rate swung three to one from turn to turn, and the
/// plan with it).
fn research_turns(g: &Game, p: PlayerId, techs: &[TechType]) -> i64 {
    let team = g.players[p].team;
    let hundredths: i64 = techs.iter().map(|&t| g.team_get_research_left(team, t).max(0) as i64 * 100 / g.player_calculate_research_rate(p, Some(t)).max(1) as i64).sum();
    (hundredths + 99) / 100
}

/// Hammers per turn of our `n` best production cities together.
fn hammers_per_turn(g: &Game, p: PlayerId, n: usize) -> i64 {
    let mut prods: Vec<i64> = g.players[p].cities.iter().map(|&c| g.city_yield_rate(c, YieldType::YIELD_PRODUCTION).max(1) as i64).collect();
    prods.sort_unstable_by(|a, b| b.cmp(a));
    prods.iter().take(n.max(1)).sum::<i64>().max(1)
}

// ----------------------------------------------------------------------------
// Tower of Mastery
// ----------------------------------------------------------------------------

/// Progress toward the Tower of Mastery.
#[derive(Clone, Debug, Default)]
pub struct TowerState {
    /// What is still to build (this civ's buildings): the lesser towers we go for -- the Tower
    /// of Mastery needs two of the four, and we pick the nearest ([`tower_state`]) -- then the
    /// Tower of Mastery. Empty when it stands.
    pub missing: Vec<BuildingType>,
    /// Techs still to research for them (prerequisites included), and for the mana below.
    pub techs: Vec<TechType>,
    pub beakers: i64,
    /// Hammers still to put into those lesser towers and into the Tower of Mastery.
    pub lesser_hammers: i64,
    pub mastery_hammers: i64,
    /// The Tower of Mastery, while it does not stand.
    pub mastery: Option<BuildingType>,
    /// The manas those lesser towers still lack (a tower needs two of its four spheres, the
    /// Tower of Divination three: the Tower of the Elements two of Air, Earth, Fire and Water
    /// mana, and so on), those a deposit of ours can give first.
    pub mana: Vec<BonusType>,
    /// Plots of ours with a sphere's resource whose mana does not count yet
    /// (`mana::waiting_deposits`): each counts once we know its sphere's technology.
    pub deposits: Vec<(PlotIdx, BonusType)>,
}

/// Raw mana nodes (`BONUS_MANA`) on our plots in our cities' radius, in plot order.
pub fn raw_mana_plots(g: &Game, p: PlayerId) -> Vec<PlotIdx> {
    let Some(raw) = statics(g.d).raw_mana else { return Vec::new() };
    let mut out: Vec<PlotIdx> = Vec::new();
    for &c in &g.players[p].cities {
        for i in 0..ffh_core::defs::NUM_CITY_PLOTS {
            let Some(q) = g.city_index_plot(c, i) else { continue };
            let plot = &g.map.plots[q];
            if plot.owner == Some(p) && plot.bonus_type == Some(raw) && !out.contains(&q) {
                out.push(q);
            }
        }
    }
    out.sort_unstable();
    out
}

/// A lesser tower we lack, as a candidate for the two the Tower of Mastery needs.
struct LesserTower {
    b: BuildingType,
    /// The spheres it still lacks, those a waiting deposit of ours gives first.
    lack: Vec<BonusType>,
    /// How many of `lack` no deposit of ours gives (the AI does not trade for mana).
    without: usize,
    /// Its technology and those that make the deposits of `lack` count.
    techs: Vec<TechType>,
    beakers: i64,
    left: i64,
    started: bool,
}

/// `None` when this civ cannot build the Tower of Mastery or enough of the lesser towers.
///
/// The Tower of Mastery needs any two of the four lesser towers. Of those we lack we go for the
/// nearest: first those whose spheres we have or have a deposit for, then one a city has put
/// hammers into, then the least research, then the fewest hammers.
pub fn tower_state(g: &Game, p: PlayerId) -> Option<TowerState> {
    let d = g.d;
    let s = statics(d);
    let mastery_class = s.mastery?;
    let team = g.players[p].team;
    let civ = g.player_get_civilization_type(p)?;
    let mut st = TowerState::default();
    if g.players[p].building_class_count[mastery_class] > 0 {
        return Some(st);
    }
    let mastery = d.civ_building(civ, mastery_class)?;
    if d.buildings[mastery].production_cost <= 0 {
        return None;
    }
    let left = |b: BuildingType| {
        let progress = g.players[p].cities.iter().map(|&c| g.cities[c].building_production[b]).max().unwrap_or(0);
        ((g.player_get_production_needed_building(p, b) - progress).max(0) as i64, progress > 0)
    };
    let mut needed: Vec<TechType> = building_techs(&d.buildings[mastery]);
    let lesser: Vec<BuildingClassType> = s.tower_classes.iter().copied().filter(|&bc| bc != mastery_class).collect();
    let held = lesser.iter().filter(|&&bc| g.players[p].building_class_count[bc] > 0).count();
    let want = s.towers_needed.saturating_sub(held);
    if want > 0 {
        // Our deposits whose mana does not count yet (an outlawed one never will).
        let waiting = crate::mana::waiting_deposits(g, p);
        let gives = |bn: BonusType| waiting.iter().any(|&(_, b)| b == bn) && !crate::mana::outlawed(g, p, bn);
        let mut towers: Vec<LesserTower> = Vec::new();
        for &bc in &lesser {
            let Some(b) = d.civ_building(civ, bc) else { continue };
            let info = &d.buildings[b];
            if g.players[p].building_class_count[bc] > 0 || info.production_cost <= 0 {
                continue;
            }
            let spheres: Vec<BonusType> = info.prereq_or_bonuses.iter().flatten().copied().collect();
            let have = spheres.iter().filter(|&&bn| g.player_has_bonus(p, bn)).count();
            let short = if spheres.is_empty() { 0 } else { (info.prereq_or_bonuses_needed.max(0) as usize).saturating_sub(have) };
            let mut lack: Vec<BonusType> = spheres.iter().copied().filter(|&bn| !g.player_has_bonus(p, bn)).collect();
            lack.sort_by_key(|&bn| !gives(bn));
            lack.truncate(short);
            if lack.len() < short {
                continue;
            }
            // A lacking mana comes from a deposit of ours once we know its sphere's technology
            // (and the technology that lets the sphere be traded: Fire and Death need Knowledge
            // of the Ether).
            let mut techs = building_techs(info);
            for &bn in lack.iter().filter(|&&bn| gives(bn)) {
                techs.extend(d.bonuses[bn].tech_free);
                techs.extend(d.bonuses[bn].tech_city_trade);
            }
            let (left, started) = left(b);
            let beakers = beakers(g, team, &tech_path(g, team, &techs));
            towers.push(LesserTower { b, without: lack.iter().filter(|&&bn| !gives(bn)).count(), lack, techs, beakers, left, started });
        }
        if towers.len() < want {
            return None;
        }
        towers.sort_by_key(|t| (t.without, !t.started, t.beakers, t.left, t.b));
        for t in towers.into_iter().take(want) {
            st.missing.push(t.b);
            st.lesser_hammers += t.left;
            needed.extend(t.techs);
            for bn in t.lack {
                if !st.mana.contains(&bn) {
                    st.mana.push(bn);
                }
            }
        }
        if !st.mana.is_empty() {
            st.deposits = waiting;
        }
    }
    st.mastery_hammers = left(mastery).0;
    st.missing.push(mastery);
    st.mastery = Some(mastery);
    st.techs = tech_path(g, team, &needed);
    st.beakers = beakers(g, team, &st.techs);
    Some(st)
}

/// Turns until `p` could have the Tower of Mastery: research of the missing techs, those that
/// make our mana deposits count included (the lesser towers we go for are built meanwhile, one
/// in each of our best cities), then the Tower of Mastery in the best city. `None` when it
/// stands, or when one of the two lesser towers lacks a sphere no deposit of ours can give.
pub fn tower_eta(g: &Game, p: PlayerId) -> Option<i32> {
    let st = tower_state(g, p)?;
    if st.missing.is_empty() {
        return None;
    }
    // Every missing sphere needs a deposit of ours (the AI does not trade for mana).
    if g.players[p].cities.is_empty() || st.mana.iter().any(|&bn| !st.deposits.iter().any(|&(_, b)| b == bn)) {
        return None;
    }
    let builders = hammers_per_turn(g, p, st.missing.len().saturating_sub(1));
    let research = research_turns(g, p, &st.techs);
    let lesser = st.lesser_hammers / builders;
    let mastery = st.mastery.and_then(|b| wonder_city(g, p, b)).map_or(FAR as i64, |c| wonder_turns(g, c, st.mastery_hammers));
    Some((research.max(lesser) + mastery).min(FAR as i64) as i32)
}

/// Has `p` begun the Tower of Mastery: it researches a technology of the Tower's path, a city of
/// ours has put hammers into a tower we lack, or the lesser towers it needs all stand. (The
/// estimate swings by a third from turn to turn with the research slider and the cities'
/// production; without this the plan came and went with it, and the research between went
/// elsewhere.)
pub fn tower_begun(g: &Game, p: PlayerId) -> bool {
    let Some(st) = tower_state(g, p) else { return false };
    // The lesser towers it needs all stand: only the Tower of Mastery (the last entry) is left.
    if st.missing.len() == 1 {
        return true;
    }
    g.player_get_current_research(p).is_some_and(|t| st.techs.contains(&t)) || st.missing.iter().any(|&b| g.players[p].cities.iter().any(|&c| g.cities[c].building_production[b] > 0))
}

/// The city of `p` that builds lifeboat wonder `b` (one city builds it: the rules let no second
/// city start it): the one that has put the most into it, else our best production city.
pub fn wonder_city(g: &Game, p: PlayerId, b: BuildingType) -> Option<CityId> {
    let started = g.players[p].cities.iter().copied().filter(|&c| g.cities[c].building_production[b] > 0).max_by_key(|&c| (g.cities[c].building_production[b], std::cmp::Reverse(c)));
    started.or_else(|| ranked_by_production(g, p).first().copied())
}

/// Turns city `c` takes over `hammers` of a lifeboat wonder: at two thirds of its production
/// of today (a city gives up to 30% to the muster pool, and loses production once the counter
/// is at 100: [`WONDER_RATE`]).
fn wonder_turns(g: &Game, c: CityId, hammers: i64) -> i64 {
    let rate = (g.city_yield_rate(c, YieldType::YIELD_PRODUCTION).max(1) as i64 * WONDER_RATE.0 / WONDER_RATE.1).max(1);
    (hammers + rate - 1) / rate
}

/// The share of its production of today a city puts into a lifeboat wonder over the build
/// (numerator, denominator).
const WONDER_RATE: (i64, i64) = (2, 3);

// ----------------------------------------------------------------------------
// Culture
// ----------------------------------------------------------------------------

/// Culture slider steps the culture lifeboat may take from research (the lowest that is enough).
pub const CULTURE_SLIDERS: [i32; 2] = [20, 40];

/// Our bid for the culture lifeboat (the most cultured city when the counter reaches 100, if
/// it is Influential or higher): the city, and the least effort that gets it there.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CultureBid {
    pub city: CityId,
    /// The city builds for culture: culture buildings, else its production turned to culture.
    pub build: bool,
    /// The culture slider it takes.
    pub slider: i32,
    /// Technologies to research first: those that let production be turned to culture and the
    /// slider be set (Drama), when the effort needs them and we lack them.
    pub techs: Vec<TechType>,
}

/// City `c`'s culture a turn (x100) with its owner's culture slider at `slider` percent and,
/// with `process`, its production turned to culture (`PROCESS_CULTURE`), whether or not its
/// owner can do either yet: its rate of today, less what today's slider and culture process
/// give, plus what these would.
fn culture_rate(g: &Game, c: CityId, slider: i32, process: bool) -> i64 {
    let s = statics(g.d);
    let p = g.cities[c].owner;
    let i = CommerceType::COMMERCE_CULTURE.idx();
    let rate = g.city_commerce_rate_times100(c, CommerceType::COMMERCE_CULTURE) as i64;
    let modifier = g.city_total_commerce_rate_modifier(c, CommerceType::COMMERCE_CULTURE) as i64;
    // (As `city_update_commerce`: the modifier is on the slider's commerce only, the Culture
    // specialty's half on all of it.)
    let by_slider = g.city_yield_rate(c, YieldType::YIELD_COMMERCE).max(0) as i64 * (slider - g.players[p].commerce_percent[i]) as i64 * modifier / 100;
    // (A governed city's governor chooses its builds: no process there on our word.)
    let by_process = match s.culture_process {
        Some(pr) if !g.city_is_governed(c) && process != (g.city_production_process(c) == Some(pr)) => {
            let made = g.city_yield_rate(c, YieldType::YIELD_PRODUCTION).max(0) as i64 * g.d.processes[pr].production_to_commerce_modifier[i] as i64;
            if process { made } else { -made }
        }
        _ => 0,
    };
    let change = by_slider + by_process;
    let change = if g.city_has_specialty(c, ffh_core::city::specialties::CULTURE) { change * 3 / 2 } else { change };
    (rate + change).max(0)
}

/// City `c`'s culture (x100) in `turns` turns: at no effort until `from`, then at the effort
/// given ([`culture_rate`]).
fn culture_in(g: &Game, c: CityId, turns: i64, from: i64, slider: i32, process: bool) -> i64 {
    let from = from.clamp(0, turns);
    g.cities[c].culture[g.cities[c].owner] as i64 + from * culture_rate(g, c, 0, false) + (turns - from) * culture_rate(g, c, slider, process)
}

/// Our bid for the culture lifeboat, if one of our cities can be the most cultured in the world
/// (a tenth above the best city of any other team that can hold it, at its rate of today; above what it reaches with
/// the culture slider at its most, where its owner may bid too) and Influential when the counter
/// reaches 100 ([`turns_to_100_likely`]): the city, and the least effort that is enough in three
/// quarters of those turns against the rivals' rates of today -- none, then building for culture,
/// then the culture slider's steps -- else everything; production turned to culture and the slider
/// count from the turn their technology (Drama) is known, researched first. The estimate moves with
/// the effort itself (the citizens are put to work anew for another slider), so a bid under way (the
/// slider set, or a city run by hand turning production to culture) is kept down to four fifths of
/// the mark, and eases its slider only for an effort a tenth above it. `None` when even everything
/// is not enough, the counter is at 100 (the city is locked), or we prepare no lifeboat
/// ([`can_prepare`]).
pub fn culture_bid(g: &Game, p: PlayerId) -> Option<CultureBid> {
    if g.armageddon_began() || !can_prepare(g, p) {
        return None;
    }
    let s = statics(g.d);
    let floor = g.culture_threshold(s.lifeboat_level?) as i64 * 100;
    let turns = turns_to_100_likely(g).max(1) as i64;
    let team = g.players[p].team;
    let culture = CommerceType::COMMERCE_CULTURE;
    // The best of the rivals' cities at its rate of today, and at the most its owner can give it: one
    // that may bid too answers a bid with its culture slider. At today's rates alone we bid, its
    // slider went up, we gave up, it eased, and we bid again, every other turn.
    // (`answer` is the most already, and has no margin: of two such rivals the better one bids.)
    let (mut rival, mut answer) = (0, 0);
    for o in g.player_ids() {
        if g.player_is_barbarian(o) || g.player_demonic_only(o) || g.players[o].team == team {
            continue;
        }
        let bids = g.player_is_commerce_flexible(o, culture) && can_prepare(g, o);
        let most = CULTURE_SLIDERS.iter().fold(g.players[o].commerce_percent[culture.idx()], |a, &s| a.max(s));
        for &c in &g.players[o].cities {
            let now = g.cities[c].culture[o] as i64;
            let runs = g.city_production_process(c).is_some() && g.city_production_process(c) == s.culture_process;
            let today = now + turns * g.city_commerce_rate_times100(c, culture).max(0) as i64;
            rival = rival.max(today);
            answer = answer.max(if bids { now + turns * culture_rate(g, c, most, runs) } else { today * 11 / 10 });
        }
    }
    let need = floor.max(rival * 11 / 10 + 1);
    let need_most = floor.max(answer + 1);
    // The effort counts from the turn its technology is known (never, if it cannot be).
    let techs = tech_path(g, team, &s.culture_techs);
    let from = if techs.iter().all(|&t| g.player_can_ever_research(p, t)) { research_turns(g, p, &techs) } else { turns };
    let reach = |turns: i64, build: bool, slider: i32| g.players[p].cities.iter().map(|&c| (culture_in(g, c, turns, from, slider, build), std::cmp::Reverse(c))).max();
    let bid = |city: CityId, build: bool, slider: i32| CultureBid { city, build, slider, techs: if build { techs.clone() } else { Vec::new() } };
    // Within reach at all: everything we can do, for all the turns we count on.
    let all = *CULTURE_SLIDERS.last()?;
    let (have, std::cmp::Reverse(city)) = reach(turns, true, all)?;
    let slider_now = g.players[p].commerce_percent[culture.idx()];
    let makes_culture = |&c: &CityId| !g.city_is_governed(c) && s.culture_process.is_some() && g.city_production_process(c) == s.culture_process;
    let under_way = slider_now > 0 || g.players[p].cities.iter().any(makes_culture);
    if if under_way { have * 5 < need_most * 4 } else { have < need_most } {
        return None;
    }
    // The least effort that is enough in three quarters of them: a bid at the least effort
    // for all of them eased off as soon as its estimate was met, and came short (8 bids, 7 short
    // of the floor at 100, 3 of them by less than a fifth).
    let mut efforts = vec![(false, 0), (true, 0)];
    efforts.extend(CULTURE_SLIDERS.iter().map(|&s| (true, s)));
    for (build, slider) in efforts {
        if let Some((have, std::cmp::Reverse(city))) = reach(turns * 3 / 4, build, slider) {
            if if slider < slider_now { have * 10 >= need * 11 } else { have >= need } {
                return Some(bid(city, build, slider));
            }
        }
    }
    Some(bid(city, true, all))
}

/// Is city `c` the one its owner builds culture in for the culture lifeboat: the plan is the
/// culture lifeboat and `c` is the bid's city, with building needed ([`production`] builds
/// culture there). Read by `valuation::victory_culture_points`.
pub fn culture_city(g: &Game, c: CityId) -> bool {
    let p = g.cities[c].owner;
    plan_ours(g, p).goal() == Some(Goal::Culture) && culture_bid(g, p).is_some_and(|b| b.city == c && b.build)
}

// ----------------------------------------------------------------------------
// Domination and conquest
// ----------------------------------------------------------------------------

/// Turns a conquest of one city takes us, roughly (gathering, marching, the strike: the siege
/// operations take about one city per war of 20-40 turns).
const TURNS_PER_CITY: i32 = 30;

/// Alive civ teams other than ours and our vassals that hold cities: (team, cities, power). Not a
/// crusade's Host, whose cities go to its crusaders.
fn rivals(g: &Game, team: TeamId) -> Vec<(TeamId, i32, i64)> {
    g.civ_team_ids()
        .filter(|&t| t != team && !g.team_is_barbarian(t) && g.team_is_alive(t) && !g.team_is_crusade_host(t) && !g.teams[t].vassal[team] && g.teams[t].num_cities > 0)
        .map(|t| (t, g.teams[t].num_cities, g.team_get_power(t, true) as i64))
        .collect()
}

/// Domination: when we already hold half the land needed, the cities to take for the rest at
/// [`TURNS_PER_CITY`] each (0 when both shares are met).
pub fn domination_eta(g: &Game, p: PlayerId) -> Option<i32> {
    let v = statics(g.d).domination?;
    if !g.is_victory_valid(v) || g.domination_land() <= 0 {
        return None;
    }
    let team = g.players[p].team;
    let land = g.team_domination_land(team) as i64;
    let need_land = g.domination_land() as i64 * g.adjusted_land_percent(v) as i64 / 100;
    let pop = g.team_get_total_population(team, true) as i64;
    let need_pop = g.total_population as i64 * g.adjusted_population_percent(v) as i64 / 100;
    if land >= need_land && pop >= need_pop {
        return Some(0);
    }
    if land * 2 < need_land {
        return None;
    }
    let rivals = rivals(g, team);
    let their_cities: i64 = rivals.iter().map(|r| r.1 as i64).sum();
    let their_land: i64 = rivals.iter().map(|r| g.team_get_total_land(r.0, false) as i64).sum();
    if their_cities == 0 {
        return None;
    }
    let per_city = (their_land / their_cities).max(1);
    let cities = ((need_land - land).max(0) + per_city - 1) / per_city;
    let their_pop: i64 = rivals.iter().map(|r| g.teams[r.0].total_population as i64).sum();
    let pop_per_city = (their_pop / their_cities).max(1);
    let cities = cities.max(((need_pop - pop).max(0) + pop_per_city - 1) / pop_per_city);
    Some((cities.max(1) * TURNS_PER_CITY as i64).min(FAR as i64) as i32)
}

/// Conquest: once our power is at least twice all the rivals' together, their cities at
/// [`TURNS_PER_CITY`] each.
pub fn conquest_eta(g: &Game, p: PlayerId) -> Option<i32> {
    let v = statics(g.d).conquest?;
    if !g.is_victory_valid(v) {
        return None;
    }
    let team = g.players[p].team;
    let rivals = rivals(g, team);
    let ours = g.team_get_power(team, true) as i64;
    let theirs: i64 = rivals.iter().map(|r| r.2).sum();
    if ours < theirs * 2 {
        return None;
    }
    let cities: i64 = rivals.iter().map(|r| r.1 as i64).sum();
    Some((cities * TURNS_PER_CITY as i64).min(FAR as i64) as i32)
}

// ----------------------------------------------------------------------------
// Altar of the Luonnotar
// ----------------------------------------------------------------------------

/// The altar stage the team has reached (index into `altar_stages`, `None` before the first).
pub fn altar_stage(g: &Game, team: TeamId) -> Option<usize> {
    let s = statics(g.d);
    s.altar_stages.iter().rposition(|&bc| g.teams[team].building_class_count[bc] > 0)
}

/// Our city with the altar's stage before the last (Consecrated): where the final altar is built.
pub fn altar_city(g: &Game, p: PlayerId) -> Option<CityId> {
    let s = statics(g.d);
    let bc = *s.altar_stages.iter().rev().nth(1)?;
    let b = g.d.civ_building(g.player_get_civilization_type(p)?, bc)?;
    g.players[p].cities.iter().copied().find(|&c| g.cities[c].num_real_building[b] > 0)
}

/// The final Altar of the Luonnotar: only once the stage before it (Consecrated) stands, the
/// final altar's research and hammers. (The stages before are Great Prophets' work:
/// [`altar_work`].) `None` when it stands.
pub fn altar_eta(g: &Game, p: PlayerId) -> Option<i32> {
    let d = g.d;
    let s = statics(d);
    if s.altar_stages.len() < 2 {
        return None;
    }
    let team = g.players[p].team;
    let stage = altar_stage(g, team)?;
    let last = s.altar_stages.len() - 1;
    if stage + 1 != last {
        return None;
    }
    let civ = g.player_get_civilization_type(p)?;
    let b = d.civ_building(civ, s.altar_stages[last])?;
    if d.buildings[b].production_cost <= 0 {
        return None;
    }
    let techs = tech_path(g, team, &building_techs(&d.buildings[b]));
    let research = research_turns(g, p, &techs);
    // (The final altar goes where the Consecrated altar stands.)
    let city = altar_city(g, p)?;
    let left = (g.player_get_production_needed_building(p, b) - g.cities[city].building_production[b]).max(0) as i64;
    Some((research + wonder_turns(g, city, left)).min(FAR as i64) as i32)
}

/// The Altar stage great person `u` of `p` makes next, with each city that can take it, best first:
/// the first stage in the capital, else in our other cities by their production; a later one where
/// the Altar stands. Empty when we prepare no lifeboat ([`can_prepare`]), fewer than 10 turns are left
/// for the rest, `u` makes no such stage, or no city of ours can take it (an evil civilization).
pub fn altar_work(g: &Game, p: PlayerId, u: UnitId) -> Vec<(CityId, BuildingType)> {
    if !can_prepare(g, p) || prep_turns(g) < 10 {
        return Vec::new();
    }
    let Some(b) = next_altar_stage(g, p).filter(|&b| g.d.units[g.units[u].unit_type].buildings[b]) else { return Vec::new() };
    let capital = g.player_get_capital_city(p);
    let cities = capital.into_iter().chain(ranked_by_production(g, p).into_iter().filter(|&c| Some(c) != capital));
    cities.filter(|&c| g.unit_can_construct(u, g.city_plot(c), Some(b), false)).map(|c| (c, b)).collect()
}

/// The stage of the Altar a Great Prophet of `p` would make next: none once only the final altar, a
/// city's work, is left.
fn next_altar_stage(g: &Game, p: PlayerId) -> Option<BuildingType> {
    let d = g.d;
    let s = statics(d);
    let last = s.altar_stages.len().checked_sub(1)?;
    let next = altar_stage(g, g.players[p].team).map_or(0, |i| i + 1);
    if next >= last {
        return None;
    }
    d.civ_building(g.player_get_civilization_type(p)?, s.altar_stages[next])
}

// ----------------------------------------------------------------------------
// The plan
// ----------------------------------------------------------------------------

/// Every victory `p` could win before the counter reaches 100, with its estimate (unsorted).
pub fn races(g: &Game, p: PlayerId) -> Vec<Race> {
    let mut out = Vec::new();
    let mut add = |goal: Goal, eta: Option<i32>| {
        if let Some(eta) = eta.filter(|&e| e < FAR) {
            out.push(Race { goal, eta });
        }
    };
    // Once the counter has reached 100 domination is off.
    let before = !g.armageddon_began();
    add(Goal::Domination, domination_eta(g, p).filter(|_| before));
    add(Goal::Conquest, conquest_eta(g, p));
    out
}

/// The lifeboats of its own `p` could have in time, each with its estimate (unsorted; empty
/// when it prepares none, [`can_prepare`]): the Tower of Mastery and the final Altar when they
/// can stand [`PREP_MARGIN`] turns before the end ([`prep_turns`]; a Tower begun,
/// [`tower_begun`], with half again as long), the culture lifeboat when a city of ours can be
/// the one ([`culture_bid`]; due when we count on the counter reaching 100).
pub fn prep_races(g: &Game, p: PlayerId) -> Vec<Race> {
    let mut out = Vec::new();
    if !can_prepare(g, p) {
        return out;
    }
    let deadline = prep_turns(g) - PREP_MARGIN;
    // A Tower begun is kept while its estimate is within half again the turns left.
    let tower = tower_eta(g, p).filter(|&e| e <= deadline || e * 2 <= deadline * 3 && tower_begun(g, p));
    for (goal, eta) in [(Goal::Tower, tower), (Goal::Altar, altar_eta(g, p).filter(|&e| e <= deadline))] {
        if let Some(eta) = eta {
            out.push(Race { goal, eta });
        }
    }
    if culture_bid(g, p).is_some() {
        out.push(Race { goal: Goal::Culture, eta: turns_to_100_likely(g) });
    }
    out
}

/// What the goals are compared by, nearest first: the estimate, but for the culture lifeboat the doom
/// clock's whole count. Its bid stands or falls with an estimate of every rival's culture, and no
/// bid takes the plan (and the research) from a Tower under way that stands a little after 100.
fn order_eta(g: &Game, r: &Race) -> i32 {
    if r.goal == Goal::Culture { turns_to_100(g) } else { r.eta }
}

/// The victory `p` is nearest to (fewest turns, ties by goal order).
pub fn best_race(g: &Game, p: PlayerId) -> Option<Race> {
    races(g, p).into_iter().min_by_key(|r| (r.eta, r.goal))
}

/// Our team's share of the world (score v2) against the best other team's: (ours, best other),
/// in basis points.
fn shares(g: &Game, team: TeamId) -> (i64, i64) {
    let scores = g.world_scores();
    let mut teams: Vec<(TeamId, i64)> = Vec::new();
    for q in g.civ_player_ids() {
        let pl = &g.players[q];
        if !pl.alive || g.team_is_barbarian(pl.team) {
            continue;
        }
        match teams.iter_mut().find(|(t, _)| *t == pl.team) {
            Some(e) => e.1 += scores[q.idx()] as i64,
            None => teams.push((pl.team, scores[q.idx()] as i64)),
        }
    }
    let ours = teams.iter().find(|(t, _)| *t == team).map_or(0, |e| e.1);
    let other = teams.iter().filter(|(t, _)| *t != team).map(|e| e.1).max().unwrap_or(0);
    (ours, other)
}

/// Is `p` planning for a victory yet: from [`start_turn`], or from half of it when our team
/// holds 1.5x the share of the world of the next team.
pub fn active(g: &Game, p: PlayerId) -> bool {
    // (The ending decides the game from the turn the counter reaches 100.)
    if g.armageddon_began() {
        return true;
    }
    let start = start_turn(g);
    let turn = g.game_turn();
    if turn >= start {
        return true;
    }
    if turn < start / 2 {
        return false;
    }
    // A civilization on the way to a lifeboat of its own starts sooner.
    if crate::grand_plan::route(g, p) == Route::BuildLifeboat && turn * 4 >= start * 3 {
        return true;
    }
    let (ours, other) = shares(g, g.players[p].team);
    ours * 2 >= other * 3
}

/// A rival is a threat when its estimate is at most this many turns (normal speed: 60).
pub fn threat_horizon(g: &Game) -> i32 {
    (start_turn(g) * 60 / 200).max(10)
}

/// Our part of the plan only (no rival): what production, research and the sliders need. Six
/// times cheaper than [`plan`].
pub fn plan_ours(g: &Game, p: PlayerId) -> Plan {
    let pl = &g.players[p];
    if !pl.alive || g.player_is_barbarian(p) || pl.cities.is_empty() || !active(g, p) {
        return Plan::default();
    }
    let left = turns_left(g);
    // The ending: a lifeboat (or the Endless Winter) we hold is our victory, due when the timer (the
    // winter's clock) runs out.
    if crate::ending::stance(g, p) == crate::ending::Stance::Hold {
        let left = g.winter_turns_left().filter(|_| g.winter_holder() == Some(pl.team)).unwrap_or(left);
        return Plan { ours: Some(Race { goal: Goal::Lifeboat, eta: left }), rival: None };
    }
    // A victory in the turns left, or a lifeboat of our own in time: the nearest.
    // The route's kind first (`grand_plan.rs`).
    let conquest = |r: &Race| matches!(r.goal, Goal::Domination | Goal::Conquest);
    let off_route = |r: &Race| match crate::grand_plan::route(g, p) {
        Route::Domination => !conquest(r),
        Route::BuildLifeboat => conquest(r),
        _ => false,
    };
    let ours = races(g, p).into_iter().filter(|r| r.eta <= left).chain(prep_races(g, p)).min_by_key(|r| (off_route(r), order_eta(g, r), r.goal));
    Plan { ours, rival: None }
}

/// The plan of player `p` now (see the module comment).
pub fn plan(g: &Game, p: PlayerId) -> Plan {
    let pl = &g.players[p];
    if !pl.alive || g.player_is_barbarian(p) || pl.cities.is_empty() || !active(g, p) {
        return Plan::default();
    }
    let left = turns_left(g);
    let ours = plan_ours(g, p).ours;
    // The ending: the holder of the lifeboat we want is the rival to stop, whatever else.
    if let Some(q) = crate::ending::rival(g, p) {
        return Plan { ours, rival: Some((q, Race { goal: Goal::Lifeboat, eta: left })) };
    }
    let team = pl.team;
    let horizon = threat_horizon(g);
    let mut rival: Option<(PlayerId, Race)> = None;
    for q in g.civ_player_ids() {
        let ql = &g.players[q];
        if q == p || !ql.alive || ql.team == team || g.player_is_barbarian(q) || g.player_is_crusade_host(q) || ql.cities.is_empty() || g.teams[ql.team].vassal[team] {
            continue;
        }
        let Some(r) = best_race(g, q) else { continue };
        if r.eta > horizon || r.eta > left || ours.is_some_and(|o| order_eta(g, &o) <= r.eta) {
            continue;
        }
        if rival.map_or(true, |(rq, rr)| (r.eta, q) < (rr.eta, rq)) {
            rival = Some((q, r));
        }
    }
    Plan { ours, rival }
}

/// One line for traces.
pub fn describe(g: &Game, p: PlayerId, plan: &Plan) -> String {
    let ours = plan.ours.map_or("none".to_string(), |r| format!("{:?} in {}", r.goal, r.eta));
    let rival = plan.rival.map_or(String::new(), |(q, r)| format!(", rival p{} {:?} in {}", q.0, r.goal, r.eta));
    let detail = match (plan.goal(), tower_state(g, p)) {
        (Some(Goal::Tower), Some(st)) => format!(
            "; towers missing {}, techs {:?}, {} beakers, hammers {}+{}, without mana {}, mana deposits waiting {}",
            st.missing.len(),
            st.techs.iter().map(|&t| g.d.techs[t].base.type_.as_str()).collect::<Vec<_>>(),
            st.beakers,
            st.lesser_hammers,
            st.mastery_hammers,
            st.mana.len(),
            st.deposits.len()
        ),
        _ => String::new(),
    };
    format!("victory plan: {ours}{rival} ({} turns left){detail}", turns_left(g))
}

// ----------------------------------------------------------------------------
// Pursuit: research, production, sliders
// ----------------------------------------------------------------------------

/// Technologies our goal still needs (researched first, `research::choose`): the towers'
/// techs, the final altar's, the culture bid's.
pub fn goal_techs(g: &Game, p: PlayerId, plan: &Plan) -> Vec<TechType> {
    let d = g.d;
    let team = g.players[p].team;
    match plan.goal() {
        Some(Goal::Tower) => tower_state(g, p).map_or(Vec::new(), |s| s.techs),
        Some(Goal::Altar) => {
            let s = statics(d);
            let Some(civ) = g.player_get_civilization_type(p) else { return Vec::new() };
            match s.altar_stages.last().and_then(|&bc| d.civ_building(civ, bc)) {
                Some(b) => tech_path(g, team, &building_techs(&d.buildings[b])),
                None => Vec::new(),
            }
        }
        Some(Goal::Culture) => culture_bid(g, p).map_or(Vec::new(), |b| b.techs),
        _ => Vec::new(),
    }
}

/// Our cities by production, best first (ties to the older city).
fn ranked_by_production(g: &Game, p: PlayerId) -> Vec<CityId> {
    let mut v: Vec<(CityId, i32)> = g.players[p].cities.iter().map(|&c| (c, g.city_yield_rate(c, YieldType::YIELD_PRODUCTION))).collect();
    v.sort_by_key(|&(c, prod)| (std::cmp::Reverse(prod), c));
    v.into_iter().map(|(c, _)| c).collect()
}

/// Culture (x100) a building adds to city `c` per turn: flat culture, and its culture modifier
/// on what the city makes now.
fn building_culture(g: &Game, c: CityId, b: BuildingType) -> i32 {
    let info = &g.d.buildings[b];
    let i = CommerceType::COMMERCE_CULTURE.idx();
    let rate = g.city_commerce_rate(c, CommerceType::COMMERCE_CULTURE).max(0);
    (info.commerce_change[i] + info.obsolete_safe_commerce_change[i]) * 100 + info.commerce_modifier[i] * rate
}

/// A goal this close (turns) comes before expansion and the army in production.
pub const URGENT: i32 = 30;

/// What city `c` builds for our goal, if anything (asked by production after the garrison, the
/// first army and the workers; with `urgent_only`, before expansion, and only when the goal is
/// [`URGENT`]): the towers in our best cities (the Tower of Mastery in the best one; the rules
/// let only one city build each); for the culture lifeboat, in the bid's city when it must
/// build ([`culture_bid`]), culture buildings and wonders, else culture from production
/// (`PROCESS_CULTURE`); the final altar where the Consecrated altar stands.
pub fn production(g: &Game, c: CityId, urgent_only: bool) -> Option<crate::production::Choice> {
    use crate::production::Choice;
    let d = g.d;
    let p = g.cities[c].owner;
    let plan = plan_ours(g, p);
    // (A lifeboat of our own is urgent once the timer runs: nothing else is left to win by.)
    let timer = g.armageddon_began() && matches!(plan.goal(), Some(Goal::Tower | Goal::Altar));
    if urgent_only && !timer && plan.ours.map_or(true, |r| r.eta > URGENT) {
        return None;
    }
    match plan.goal()? {
        Goal::Tower => {
            let st = tower_state(g, p)?;
            let ranked = ranked_by_production(g, p);
            let rank = ranked.iter().position(|&o| o == c)?;
            // The last entry is the Tower of Mastery: one city's ([`wonder_city`]; it needs two
            // lesser towers, so the rules refuse it until they stand).
            for &b in st.missing.iter().rev() {
                let here = if Some(b) == st.mastery { wonder_city(g, p, b) == Some(c) } else { rank < st.missing.len() };
                if here && g.city_can_construct(c, b, false, false, false) {
                    return Some(Choice::Construct(b));
                }
            }
            crate::trace!(g, p, "{}: no tower to build (rank {} of {})", g.cities[c].name, rank, ranked.len());
            None
        }
        Goal::Culture => {
            if !culture_bid(g, p).is_some_and(|b| b.city == c && b.build) {
                return None;
            }
            let mut best: Option<(BuildingType, i64)> = None;
            for b in d.buildings.keys() {
                let gain = building_culture(g, c, b);
                if gain <= 0 || !g.city_can_construct(c, b, false, false, false) {
                    continue;
                }
                let turns = g.city_production_turns_left_building(c, b, 0).max(1);
                if turns > 40 {
                    continue;
                }
                let score = gain as i64 * 100 / (turns as i64 + 3);
                if best.map_or(true, |(_, s)| score > s) {
                    best = Some((b, score));
                }
            }
            if let Some((b, _)) = best {
                return Some(Choice::Construct(b));
            }
            statics(d).culture_process.filter(|&pr| g.city_can_maintain(c, pr, false)).map(Choice::Maintain)
        }
        Goal::Altar => {
            let s = statics(d);
            let civ = g.player_get_civilization_type(p)?;
            let b = d.civ_building(civ, *s.altar_stages.last()?)?;
            g.city_can_construct(c, b, false, false, false).then_some(Choice::Construct(b))
        }
        Goal::Domination | Goal::Conquest | Goal::Lifeboat => None,
    }
}

/// Is city `c` building a lifeboat wonder (the Tower of Mastery, the final Altar)? Its
/// production is emphasized and hurried (`production::wonder_emphasis`, `empire::hurry`).
pub fn builds_lifeboat(g: &Game, c: CityId) -> bool {
    g.city_production_building(c).is_some_and(|b| g.d.buildings[b].lifeboat)
}

/// The culture slider our goal wants: 0 unless the culture lifeboat, then its bid's
/// ([`culture_bid`]: the lowest of [`CULTURE_SLIDERS`] that is enough, 0 when none is needed).
pub fn culture_slider(g: &Game, p: PlayerId) -> i32 {
    if plan_ours(g, p).goal() != Some(Goal::Culture) || !g.player_is_commerce_flexible(p, CommerceType::COMMERCE_CULTURE) {
        return 0;
    }
    culture_bid(g, p).map_or(0, |b| b.slider)
}

/// Extra defenders city `c` keeps for our goal: two in a city with a lifeboat wonder
/// before the ending (in it, and where our Auric ascended, `ending::guard`); and, once our goal is near enough for the
/// other civs to come for it (within [`threat_horizon`] plus 30 turns), two in the cities that
/// carry it -- the culture lifeboat's city, those with or building a tower, the Altar's.
pub fn guard(g: &Game, c: CityId) -> i32 {
    guard_for(g, c, || plan_ours(g, g.cities[c].owner).ours)
}

/// The extra defenders of each of `p`'s cities that keeps some: [`guard`] and `ending::guard`.
pub fn guards(g: &Game, p: PlayerId) -> std::collections::BTreeMap<CityId, i32> {
    let ours = std::cell::OnceCell::new(); // (one plan for all the cities)
    let of = |c: CityId| guard_for(g, c, || *ours.get_or_init(|| plan_ours(g, p).ours)) + crate::ending::guard(g, c);
    g.players[p].cities.iter().map(|&c| (c, of(c))).filter(|&(_, n)| n > 0).collect()
}

/// [`guard`], with our goal as `ours` works it out.
fn guard_for(g: &Game, c: CityId, ours: impl Fn() -> Option<Race>) -> i32 {
    if !g.armageddon_began() && g.city_is_lifeboat_site(c) {
        return 2;
    }
    let p = g.cities[c].owner;
    let Some(race) = ours() else { return 0 };
    if race.eta > threat_horizon(g) + 30 {
        return 0;
    }
    let d = g.d;
    let civ = g.city_civilization_type(c);
    let stands_or_built = |bc: BuildingClassType| d.civ_building(civ, bc).is_some_and(|b| g.cities[c].num_real_building[b] > 0 || g.city_production_building(c) == Some(b));
    let carries = match race.goal {
        Goal::Culture => culture_bid(g, p).is_some_and(|b| b.city == c),
        Goal::Tower => statics(d).tower_classes.iter().any(|&bc| stands_or_built(bc)),
        Goal::Altar => statics(d).altar_stages.iter().any(|&bc| stands_or_built(bc)),
        _ => false,
    };
    if carries {
        2
    } else {
        0
    }
}

/// A great person with a great work (the Great Bard: 4000 culture) of a civilization bidding
/// for the culture lifeboat performs it in the bid's city. Returns whether it got orders (not when
/// no way leads to the city).
pub fn great_work(g: &mut Game, v: &mut crate::view::View, grp: GroupId, u: UnitId) -> bool {
    use crate::units::{alive, move_to, push, route_flags, skip};
    let p = v.p;
    if g.d.units[g.units[u].unit_type].great_work_culture <= 0 || plan_ours(g, p).goal() != Some(Goal::Culture) {
        return false;
    }
    let Some(bid) = culture_bid(g, p) else { return false };
    let c = bid.city;
    let tp = g.city_plot(c);
    if g.unit_plot(u) != tp {
        // With no way there (another landmass, closed borders) he is of use elsewhere.
        let Some(flags) = route_flags(g, grp, tp) else { return false };
        crate::trace!(g, p, "great work in {} for the culture lifeboat", g.cities[c].name);
        move_to(g, grp, tp, flags);
        if !alive(g, grp) {
            return true;
        }
        push(g, grp, MissionType::MISSION_GREAT_WORK, -1, -1, 0, true);
    } else if g.unit_can_great_work(u, tp) {
        push(g, grp, MissionType::MISSION_GREAT_WORK, -1, -1, 0, false);
    }
    if alive(g, grp) && g.group_ready_to_move(grp, false) {
        skip(g, grp);
    }
    true
}

// ----------------------------------------------------------------------------
// War: our domination or conquest, a rival about to win
// ----------------------------------------------------------------------------

/// Does our goal call for wars of conquest (domination, conquest)?
pub fn wants_conquest(plan: &Plan) -> bool {
    matches!(plan.goal(), Some(Goal::Domination) | Some(Goal::Conquest))
}

/// The rival team our plan says to stop, if any.
pub fn rival_team(g: &Game, plan: &Plan) -> Option<TeamId> {
    plan.rival.map(|(q, _)| g.players[q].team)
}

/// Extra campaign value of city `c` for us: the cities of a rival near domination or conquest.
pub fn rival_city_bonus(g: &Game, plan: &Plan, c: CityId) -> i32 {
    let Some((q, race)) = plan.rival else { return 0 };
    if g.cities[c].owner != q {
        return 0;
    }
    match race.goal {
        // Their land and people: every city counts, the big ones most (city_value already).
        Goal::Domination | Goal::Conquest => 500,
        // Preparing a lifeboat makes nobody a rival before 100; from 100 on a lifeboat is valued
        // for every lifeboat alike (`ending::city_bonus`, in the campaign).
        Goal::Tower | Goal::Culture | Goal::Altar | Goal::Lifeboat => 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The culture a city is counted on at another slider or with its production turned to culture is
    /// what the rules then give, in a city with the Culture specialty and with a culture modifier too.
    #[test]
    fn the_culture_rate_is_the_rules() {
        let culture = CommerceType::COMMERCE_CULTURE;
        for (specialty, modifier) in [(false, 0), (true, 0), (false, 50), (true, 50)] {
            let mut g = crate::testkit::one_landmass_game(4);
            let (d, p) = (g.d, PlayerId(0));
            let c = g.player_init_city(p, 5, 5, true, true);
            g.city_clear_order_queue(c);
            g.city_set_base_yield_rate(c, YieldType::YIELD_COMMERCE, 60);
            g.city_set_base_yield_rate(c, YieldType::YIELD_PRODUCTION, 20);
            if specialty {
                g.cities[c].specialty = Some(ffh_core::city::specialties::CULTURE);
            }
            assert_eq!(g.city_has_specialty(c, ffh_core::city::specialties::CULTURE), specialty);
            g.cities[c].commerce_rate_modifier[culture.idx()] += modifier;
            g.city_update_commerces(c);
            let expected = [(0, false), (40, false), (40, true), (0, true)].map(|(s, pr)| culture_rate(&g, c, s, pr));
            let rate = |g: &Game| g.city_commerce_rate_times100(c, culture) as i64;
            let check = |g: &Game, i: usize, s: i32, pr: bool| {
                assert!((rate(g) - expected[i]).abs() <= 2, "specialty {specialty}, modifier {modifier}, slider {s}, process {pr}: {} for {}", expected[i], rate(g));
                // And back: the rate without the effort under way.
                assert!((culture_rate(g, c, 0, false) - expected[0]).abs() <= 2);
            };
            check(&g, 0, 0, false);
            g.player_set_commerce_percent(p, culture, 40);
            check(&g, 1, 40, false);
            g.city_push_order(c, OrderType::ORDER_MAINTAIN, d.t::<ProcessType>("PROCESS_CULTURE").i(), -1, false, false, false, true);
            check(&g, 2, 40, true);
            g.player_set_commerce_percent(p, culture, 0);
            check(&g, 3, 0, true);
        }
    }
}
