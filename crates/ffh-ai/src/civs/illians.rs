//! Illians: their ritual projects raise their unique units (the owner's rule: civilizations use
//! their unique mechanics, CLAUDE.md "AI changes"). Wilboman (Hero promotion, an attacker's default
//! AI) is trained as a hero (`production::role_ok`); as an attacker he never won on cost.
//!
//! - **Ritual projects** (`projects.jsonc`, effects in `ffh/events.rs`): The White Hand
//!   (Philosophy: three Priests of Winter), Samhain (a golden age, 20 turns of happiness, and
//!   barbarian Frostlings loosed on the world), The Deepening (Priesthood: snow and tundra spread), Stir
//!   from Slumber (Fanaticism: Drifa, a dragon) and the Ascension (any one of Religious Law, Mithril
//!   Working, and Sorcery: Auric Ascended, attack 300, and the Endless Winter, a victory of our own;
//!   docs/ARMAGEDDON_ENDING.md; the plan heads for Religious Law, whose way has the others). The
//!   generic AI reaches projects only when no building has any value left, and skips most of these.
//!   Our two most productive cities build them in the order of [`RITUALS`], one each, as soon as
//!   they can (not while broke or in danger of falling, `world_rituals::in_danger`: a lair's guards
//!   next door, whom the garrison holds, kept both cities from every ritual for 100 turns; the
//!   ones that serve no war, not during one). Samhain needs no tech, and as the first thing built
//!   it cost the second city (one city at turn 50 instead of two or three): it waits for
//!   [`SAMHAIN_CITIES`]. The Ascension comes first of all once its tech is known, while broke too and at
//!   a slower pace than another ritual ([`ritual`]), where it can win ([`ascension_pays`]).
//!   A Tolerant leader's captured Illian city builds The White Hand and Stir from Slumber for its
//!   owner ([`captured_ritual`]).
//! - **Priests of Winter** once The White Hand is done: those that die or become High Priests are
//!   replaced, up to the three we may have, in the cities that build rituals ([`winter_priest`]).
//! - **Auric Ascended** fights as a hero, but for the last quarter of Armageddon's timer he stays
//!   in the city he ascended in while we hold it ([`auric_home`]).
//! - **Frozen Passage** (world spell, replacing FFH2's Stasis: the water within 2 plots of a
//!   target becomes Sea Ice, `ffh_core::ffh::world_ritual_spells::illians`) is cast only where
//!   it is worth [`MIN_WORTH`] ([`frozen_passage_worth`]): a bridge from our land to an enemy's
//!   (or, alone on our land, to a civilization no stronger than us), or the waters an enemy's
//!   cities work, never the waters our own cities work. Without such a target the cast stays
//!   pending, and the ritual is not started until one exists (`world_rituals::civ_gate`). Ad hoc
//!   (a rules change, CLAUDE.md "AI changes").
//!
//! First tried in round 5 (commit 76c1ffd; docs/AI_LOG.md): development seeds 1-40 win 12.5% ->
//! 17.5% (2/0), share at the end +269 (t 1.90); fresh seeds 5001-5064 win 15.6% -> 14.1% (2/3),
//! share at the end -40 (t -0.56): The White Hand came at turns 325-372, when Philosophy came.
//! Back since 2026-10-20 under the owner's rule.

use ffh_core::game::Game;
use ffh_core::ids::*;
use ffh_data::*;

use super::CivPlay;
use crate::production::Choice;
use crate::view::View;
use crate::Ai;
use ffh_core::ffh::world_ritual_spells::illians as ice;
use ffh_core::structs::SpellTarget;

pub struct Illians;

impl CivPlay for Illians {
    /// FfH's `AI_chooseTech` research plan (`tech_plan::goals`).
    fn tech_goals(&self, _g: &Game, _p: PlayerId) -> super::TechGoals {
        // The rituals' techs, then Wilboman's.
        super::TechGoals { beelines: vec!["TECH_PHILOSOPHY", "TECH_PRIESTHOOD", "TECH_FANATICISM", "TECH_RELIGIOUS_LAW", "TECH_IRON_WORKING"], ..Default::default() }
    }

    fn production(&self, _ai: &Ai, g: &Game, c: CityId, threat: i32) -> Option<Choice> {
        ritual(g, c).or_else(|| if ritual_city(g, c) { winter_priest(g, c, threat) } else { None })
    }

    fn turn(&self, _ai: &Ai, g: &mut Game, v: &mut View) {
        frozen_passage(g, v.p);
        // (Out of his stack before the units get their orders: he alone goes home.)
        if let Some((auric, _)) = auric_home(g, v.p) {
            if g.units[auric].group.is_some_and(|grp| g.groups[grp].units.len() > 1) {
                g.unit_join_group(auric, None, true);
            }
        }
    }

    fn unit(&self, _ai: &Ai, g: &mut Game, v: &mut View, grp: GroupId, head: UnitId) -> bool {
        let Some((auric, home)) = auric_home(g, v.p).filter(|&(auric, _)| auric == head) else { return false };
        if g.unit_plot(auric) == home {
            crate::units::hold(g, grp);
            return true;
        }
        // (With no way home he fights where he is.)
        let Some(flags) = crate::units::route_flags(g, grp, home) else { return false };
        crate::trace!(g, v.p, "Auric Ascended goes home for the end");
        crate::units::move_to(g, grp, home, flags);
        true
    }
}

/// A bridge's worth ([`frozen_passage_worth`]): it joins a land where we have a city to one
/// holding an enemy's city, or, alone on our land, a civilization no stronger than us. Ad hoc.
pub const BRIDGE: i32 = 100;
/// A bridge that opens our land to other civilizations' cities and is no [`BRIDGE`]. Ad hoc.
pub const OPENS_OUR_LAND: i32 = -50;
/// Each frozen plot an enemy's city could work. Ad hoc.
pub const HARM: i32 = 10;
/// Each frozen plot a city of ours (our team, a vassal or our master) could work. Ad hoc.
pub const OWN_COST: i32 = -30;
/// The least worth a target needs to be cast at (and the ritual to be started). Ad hoc.
pub const MIN_WORTH: i32 = 40;

/// What player `p` knows to score Frozen Passage's targets ([`frozen_passage_worth`]), gathered
/// once per decision.
struct Worth {
    /// The land areas where `p` has a city.
    home: Vec<AreaId>,
    /// Each city of another civilization (another team, not the barbarians) our team has
    /// revealed: its area, whether its team is at war with us or our war preparation's target,
    /// and whether its team's power is not above ours.
    others: Vec<(AreaId, bool, bool)>,
    /// No area of `home` holds a city of another civilization.
    alone: bool,
    /// The plots a revealed city of a team at war with us (not the barbarians) can work.
    enemy_works: Vec<bool>,
    /// The plots a city of our team, of a vassal of ours or of our master can work.
    own_works: Vec<bool>,
}

impl Worth {
    fn new(g: &Game, p: PlayerId) -> Worth {
        let team = g.players[p].team;
        let barbarian = g.barbarian_player();
        let preparing = crate::diplomacy::preparing_target(g, team);
        let our_power = g.team_get_power(team, true);
        let n = g.map.num_plots();
        let mut w = Worth { home: Vec::new(), others: Vec::new(), alone: true, enemy_works: vec![false; n], own_works: vec![false; n] };
        let mark = |mask: &mut Vec<bool>, c: CityId| {
            for i in 0..g.city_num_city_plots(c) as usize {
                if let Some(q) = g.city_index_plot(c, i) {
                    mask[q.idx()] = true;
                }
            }
        };
        for c in g.cities.ids() {
            let o = g.cities[c].owner;
            let at = g.city_plot(c);
            let ot = g.players[o].team;
            if ot == team || g.teams[ot].vassal[team] || g.teams[team].vassal[ot] {
                mark(&mut w.own_works, c);
            }
            if o == p {
                w.home.extend(g.map.plots[at].area);
            }
            if o == barbarian || ot == team || !g.map.plots[at].revealed[team] {
                continue;
            }
            let war = g.teams[team].at_war[ot];
            if war {
                mark(&mut w.enemy_works, c);
            }
            if let Some(a) = g.map.plots[at].area {
                w.others.push((a, war || preparing == Some(ot), g.team_get_power(ot, true) <= our_power));
            }
        }
        w.home.sort();
        w.home.dedup();
        w.alone = !w.others.iter().any(|o| w.home.contains(&o.0));
        w
    }

    /// The worth of Frozen Passage at `t` ([`frozen_passage_worth`]).
    fn of(&self, g: &Game, t: PlotIdx) -> i32 {
        let frozen = ice::frozen_passage_plots(g, t);
        // The land areas next to the plots it freezes (Sea Ice is land already).
        let mut areas: Vec<AreaId> = Vec::new();
        for &q in &frozen {
            for n in ice::plots_within(g, q, 1) {
                if !g.plot_is_water(n) {
                    areas.extend(g.map.plots[n].area);
                }
            }
        }
        areas.sort();
        areas.dedup();
        let far: Vec<AreaId> = areas.iter().copied().filter(|a| !self.home.contains(a)).collect();
        let joins = !far.is_empty() && areas.iter().any(|a| self.home.contains(a));
        let mut worth = 0;
        if joins {
            let beyond = || self.others.iter().filter(|o| far.contains(&o.0));
            if beyond().any(|o| o.1) || (self.alone && beyond().any(|o| o.2)) {
                worth += BRIDGE;
            } else if beyond().next().is_some() {
                worth += OPENS_OUR_LAND;
            }
        }
        let harm = frozen.iter().filter(|q| self.enemy_works[q.idx()]).count() as i32;
        let own = frozen.iter().filter(|q| self.own_works[q.idx()]).count() as i32;
        worth + harm * HARM + own * OWN_COST
    }
}

/// What Frozen Passage at `t` is worth to player `p`, from the water plots it freezes: a bridge
/// (the land areas next to them include one where we have a city and one where we have none)
/// is [`BRIDGE`] when a far area holds a city of a team at war with us or that we prepare a war
/// on, or when we are alone on our land and a far area holds a city of a civilization whose
/// team's power is not above ours; [`OPENS_OUR_LAND`] when it reaches other civilizations' cities
/// otherwise; nothing toward land with no city. Plus [`HARM`] for each frozen plot an enemy's
/// city can work and [`OWN_COST`] for each one a city of ours, a vassal's or our master's can
/// work. Barbarian cities count as nobody's; only cities our team has revealed count.
pub fn frozen_passage_worth(g: &Game, p: PlayerId, t: PlotIdx) -> i32 {
    Worth::new(g, p).of(g, t)
}

/// Frozen Passage's target for player `p` among `targets`: the one of the highest worth
/// ([`frozen_passage_worth`]), if it is at least [`MIN_WORTH`] (ties: the lower plot); else
/// none, and the cast waits.
pub fn frozen_passage_target(g: &Game, p: PlayerId, targets: &[PlotIdx]) -> Option<PlotIdx> {
    if targets.is_empty() {
        return None;
    }
    let w = Worth::new(g, p);
    targets.iter().map(|&t| (w.of(g, t), t)).filter(|&(v, _)| v >= MIN_WORTH).max_by_key(|&(v, t)| (v, std::cmp::Reverse(t))).map(|(_, t)| t)
}

/// Does Frozen Passage have a use for player `p` now: a target of its casters
/// (`frozen_passage_plots_ok`: the water we have revealed within range of our plots or of Sea
/// Ice) worth at least [`MIN_WORTH`]?
pub fn frozen_passage_has_use(g: &Game, p: PlayerId) -> bool {
    frozen_passage_target(g, p, &ice::frozen_passage_plots_ok(g, p)).is_some()
}

/// Casts Frozen Passage when `p`'s cast is pending (module doc).
fn frozen_passage(g: &mut Game, p: PlayerId) {
    let Some(spell) = g.d.ty::<SpellType>("SPELL_FROZEN_PASSAGE") else { return };
    let Some(u) = g.players[p].units.iter().copied().find(|&u| g.units.contains(u) && g.unit_can_cast_untargeted(u, spell, false)) else {
        return;
    };
    let targets: Vec<PlotIdx> = g.unit_spell_targets(u, spell).into_iter().filter_map(|t| if let SpellTarget::Plot(q) = t { Some(q) } else { None }).collect();
    let Some(t) = frozen_passage_target(g, p, &targets) else { return };
    let (x, y) = g.map.xy(t);
    crate::trace!(g, p, "Frozen Passage at ({x}, {y}): {} plots, worth {}", ice::frozen_passage_plots(g, t).len(), frozen_passage_worth(g, p, t));
    g.tel_cast_reason(u, "world", 0);
    g.unit_cast_at(u, spell, SpellTarget::Plot(t));
}

/// Auric Ascended and the plot of the city he must be alive with us holding at the end, while the
/// Endless Winter is ours to win and its clock is in its last quarter.
fn auric_home(g: &Game, p: PlayerId) -> Option<(UnitId, PlotIdx)> {
    let left = g.winter_turns_left()?;
    if left * 4 > g.winter_turns() || g.winter_holder() != Some(g.players[p].team) {
        return None;
    }
    let w = g.winter()?;
    (g.units[w.auric].owner == p).then_some((w.auric, w.plot))
}

/// The ritual projects, most wanted first, and whether we also start one at war.
const RITUALS: [(&str, bool); 5] = [
    ("PROJECT_ASCENSION", true),
    ("PROJECT_THE_WHITE_HAND", true),
    ("PROJECT_STIR_FROM_SLUMBER", true),
    ("PROJECT_SAMHAIN", false),
    ("PROJECT_THE_DEEPENING", false),
];
/// How many of our cities, the most productive first, build ritual projects at a time.
const RITUAL_CITIES: usize = 2;
/// A city that would take longer than this many turns over a ritual leaves it (the Ascension: only
/// when it would also come after the end we count on).
const RITUAL_TURNS: i32 = 60;
/// The cities we want before Samhain.
const SAMHAIN_CITIES: usize = 3;
/// The Ascension must be done this many turns before the end we count on: an estimate may be
/// wrong, and what comes after the end wins nothing.
const ASCENSION_MARGIN: i32 = 15;

/// Is `c` one of its owner's [`RITUAL_CITIES`] most productive cities?
fn ritual_city(g: &Game, c: CityId) -> bool {
    let mut cities = g.players[g.cities[c].owner].cities.clone();
    cities.sort_by_key(|&o| (std::cmp::Reverse(g.city_yield_rate(o, YieldType::YIELD_PRODUCTION)), o));
    cities.iter().take(RITUAL_CITIES).any(|&o| o == c)
}

/// A city that would take longer than this many turns over a Priest of Winter trains none. Ad hoc.
const PRIEST_TURNS: i32 = 15;

/// A Priest of Winter for an owner that has fewer than it may (the rules count those in training),
/// from a city that can train one, not threatened, its owner not broke. It gets the AI the ritual's
/// three have.
fn winter_priest(g: &Game, c: CityId, threat: i32) -> Option<Choice> {
    let d = g.d;
    let priest = d.ty::<UnitType>("UNIT_PRIEST_OF_WINTER")?;
    let ai = d.units[priest].default_unit_ai_type?;
    let ready = threat == 0 && g.city_can_train(c, priest, false, false, false, false) && g.city_production_turns_left_unit(c, priest, 0) <= PRIEST_TURNS;
    (ready && !crate::production::financial_trouble(g, g.cities[c].owner)).then_some(Choice::Train(priest, ai))
}

/// The next of [`RITUALS`] that city `c`, one of our [`RITUAL_CITIES`] most productive, can build
/// (the rules let one city at a time build each). None while broke, but for the Ascension: it is a victory,
/// so neither poverty nor slowness stops it.
fn ritual(g: &Game, c: CityId) -> Option<Choice> {
    if !ritual_city(g, c) {
        return None;
    }
    let p = g.cities[c].owner;
    let broke = crate::production::financial_trouble(g, p);
    let war = super::world_spell::war_or_preparing(g, p);
    let ascension = |name: &str| name == "PROJECT_ASCENSION";
    let most_turns = |name: &str| if ascension(name) { crate::victory::prep_turns(g).max(RITUAL_TURNS) } else { RITUAL_TURNS };
    let its_time = |name: &str| match name {
        "PROJECT_ASCENSION" => ascension_pays(g, c),
        "PROJECT_SAMHAIN" => g.players[p].cities.len() >= SAMHAIN_CITIES,
        _ => true,
    };
    let (_, pr) = RITUALS
        .iter()
        .filter(|&&(name, at_war)| (at_war || !war) && (!broke || ascension(name)) && its_time(name))
        .filter_map(|&(name, _)| g.d.ty::<ProjectType>(name).map(|pr| (name, pr)))
        .find(|&(name, pr)| g.city_can_create(c, pr, false, false) && g.city_production_turns_left_project(c, pr, 0) <= most_turns(name))?;
    // (Last: the forecast is the dearest test.)
    (!crate::world_rituals::in_danger(g, c)).then_some(Choice::Create(pr))
}

/// The [`RITUALS`] a captured city builds for its new owner: they give units and harm nobody of
/// ours, while the others loose barbarians, cool our land or set everyone on our city.
const CAPTURED_RITUALS: [&str; 2] = ["PROJECT_THE_WHITE_HAND", "PROJECT_STIR_FROM_SLUMBER"];

/// The next of [`CAPTURED_RITUALS`] for city `c`, an Illian city whose owner is of another
/// civilization (a Tolerant leader's, `Game::city_civilization_type`): in the most productive third
/// of the owner's cities that can build it (one at least), within [`RITUAL_TURNS`], not while broke
/// or in danger of falling; else a [`winter_priest`]. The owner's own module never asks for it.
pub(super) fn captured_ritual(g: &Game, c: CityId, threat: i32) -> Option<Choice> {
    let p = g.cities[c].owner;
    let illians = g.d.ty::<CivilizationType>("CIVILIZATION_ILLIANS")?;
    if g.city_civilization_type(c) != illians || g.player_get_civilization_type(p) == Some(illians) || !super::enabled(g, p) {
        return None;
    }
    if crate::production::financial_trouble(g, p) {
        return None;
    }
    let next = CAPTURED_RITUALS
        .iter()
        .filter_map(|&name| g.d.ty::<ProjectType>(name))
        .find(|&pr| g.city_can_create(c, pr, false, false) && g.city_production_turns_left_project(c, pr, 0) <= RITUAL_TURNS);
    let Some(pr) = next else { return winter_priest(g, c, threat) };
    let top = crate::production::top_production_city(g, c, |o| g.city_can_create(o, pr, false, false));
    // (Last: the forecast is the dearest test.)
    (top && !crate::world_rituals::in_danger(g, c)).then_some(Choice::Create(pr))
}

/// The Ascension's use is the Endless Winter: we can win it (no vassal, not of the demonic side
/// alone), and city `c` finishes it with the winter's clock and [`ASCENSION_MARGIN`] turns to go before
/// the end we count on (`victory::prep_turns`).
fn ascension_pays(g: &Game, c: CityId) -> bool {
    let p = g.cities[c].owner;
    if g.team_is_a_vassal(g.players[p].team) || !g.player_sides(p).mortal {
        return false;
    }
    let Some(ascension) = g.d.ty::<ProjectType>("PROJECT_ASCENSION") else { return false };
    g.city_production_turns_left_project(c, ascension, 0) + g.winter_turns() + ASCENSION_MARGIN <= crate::victory::prep_turns(g)
}

#[cfg(test)]
mod tests {
    //! Frozen Passage's targets, the ritual's gate and the Illians' Break ice, in worlds built by
    //! hand: one landmass (x 2..=17, y 3..=8, `testkit`), cut by a strait where a test needs two.

    use super::*;
    use crate::testkit::one_landmass_game_with;

    const US: PlayerId = PlayerId(0);
    const THEM: PlayerId = PlayerId(1);

    /// The Illians (player 0) and the Bannor (player 1); columns `strait` turned to coast.
    fn game(strait: Option<(i32, i32)>) -> Game {
        let mut g = one_landmass_game_with(11, &["CIVILIZATION_ILLIANS", "CIVILIZATION_BANNOR"]);
        if let Some((x0, x1)) = strait {
            let coast = g.d.t::<TerrainType>("TERRAIN_COAST");
            for x in x0..=x1 {
                for y in 3..=8 {
                    let q = g.map.plot_xy(x, y).unwrap();
                    g.plot_set_plot_type(q, PlotType::PLOT_OCEAN, false);
                    g.plot_set_terrain_type(q, coast, false);
                }
            }
            g.map_recalculate_areas();
            g.update_plot_groups();
        }
        g
    }

    /// Our best city builds the rituals in turn; the Ascension leads once its tech is known.
    #[test]
    fn the_best_city_builds_the_rituals_in_turn() {
        let mut g = game(None);
        let d = g.d;
        g.player_found(US, 4, 5);
        let c = g.players[US].cities[0];
        let team = g.players[US].team;
        g.city_set_population(c, 12);
        g.players[US].gold = 1000;
        let project = |name: &str| d.t::<ProjectType>(name);
        let learn = |g: &mut Game, name: &str| g.team_set_has_tech(team, d.t::<TechType>(name), true, Some(US), false, false);
        let done = |g: &mut Game, name: &str| {
            let pr = d.t::<ProjectType>(name);
            g.team_change_project_count(team, pr, 1);
            g.project_created_count[pr] = 1;
        };
        // (A city that needs longer than RITUAL_TURNS leaves a ritual: hurry them along.)
        for (name, _) in RITUALS {
            let pr = project(name);
            g.cities[c].project_production[pr] = d.projects[pr].production_cost - 10;
        }
        assert_eq!(ritual(&g, c), None, "Samhain waits for more cities");
        learn(&mut g, "TECH_PHILOSOPHY");
        assert_eq!(ritual(&g, c), Some(Choice::Create(project("PROJECT_THE_WHITE_HAND"))));
        done(&mut g, "PROJECT_THE_WHITE_HAND");
        learn(&mut g, "TECH_FANATICISM");
        assert_eq!(ritual(&g, c), Some(Choice::Create(project("PROJECT_STIR_FROM_SLUMBER"))), "no rival need be destroyed first");
        done(&mut g, "PROJECT_STIR_FROM_SLUMBER");
        learn(&mut g, "TECH_RELIGIOUS_LAW");
        // A vassal's winter wins nothing.
        let master = g.players[THEM].team;
        g.teams[team].vassal[master] = true;
        assert!(g.team_is_a_vassal(team));
        assert_eq!(ritual(&g, c), None, "a vassal");
        g.teams[team].vassal[master] = false;
        assert_eq!(ritual(&g, c), Some(Choice::Create(project("PROJECT_ASCENSION"))));
        // Mithril Working alone allows it as well.
        g.team_set_has_tech(team, d.t::<TechType>("TECH_RELIGIOUS_LAW"), false, Some(US), false, false);
        assert_eq!(ritual(&g, c), None);
        learn(&mut g, "TECH_MITHRIL_WORKING");
        assert_eq!(ritual(&g, c), Some(Choice::Create(project("PROJECT_ASCENSION"))));
    }

    /// Once The White Hand is done, a Priest of Winter that is gone is replaced: not a fourth, not
    /// under a threat, and not before the ritual.
    #[test]
    fn a_lost_priest_of_winter_is_replaced() {
        let mut g = game(None);
        let d = g.d;
        g.player_found(US, 4, 5);
        let c = g.players[US].cities[0];
        let team = g.players[US].team;
        g.city_set_population(c, 12);
        g.players[US].gold = 1000;
        let (hand, priest) = (d.t::<ProjectType>("PROJECT_THE_WHITE_HAND"), d.t::<UnitType>("UNIT_PRIEST_OF_WINTER"));
        g.city_change_base_yield_rate(c, YieldType::YIELD_PRODUCTION, 50);
        assert_eq!(winter_priest(&g, c, 0), None, "before the ritual");
        g.team_change_project_count(team, hand, 1);
        g.project_created_count[hand] = 1;
        let train = Some(Choice::Train(priest, UnitAIType::UNITAI_RESERVE));
        assert_eq!(winter_priest(&g, c, 0), train);
        assert_eq!(Illians.production(&Ai::new(), &g, c, 0), train);
        assert_eq!(winter_priest(&g, c, 5), None, "threatened");
        let units: Vec<UnitId> = (0..3).map(|_| g.player_init_unit(US, priest, 4, 5, None, None)).collect();
        assert_eq!(winter_priest(&g, c, 0), None, "three already");
        g.unit_kill(units[0], false, None);
        assert_eq!(winter_priest(&g, c, 0), train);
    }

    /// A Tolerant leader's captured Illian city builds the two rituals that give units, though its
    /// owner's own module knows neither, and a more productive city that cannot build them does not
    /// keep it from them. Not the others, and not while broke.
    #[test]
    fn a_tolerant_leaders_captured_city_builds_the_rituals_that_give_units() {
        let (mut g, home, captured) = crate::testkit::tolerant_game(37, "CIVILIZATION_ILLIANS");
        let d = g.d;
        let ai = Ai::new();
        let team = g.players[US].team;
        g.city_change_base_yield_rate(home, YieldType::YIELD_PRODUCTION, 100);
        g.players[US].gold = 1000;
        g.players[US].commerce_percent[CommerceType::COMMERCE_RESEARCH.idx()] = 100;
        let project = |name: &str| d.t::<ProjectType>(name);
        let (hand, stir) = (project("PROJECT_THE_WHITE_HAND"), project("PROJECT_STIR_FROM_SLUMBER"));
        for (name, _) in RITUALS {
            let pr = project(name);
            g.cities[captured].project_production[pr] = g.city_production_needed_project(captured, pr) - 1;
        }
        assert!(g.city_can_create(captured, project("PROJECT_SAMHAIN"), false, false), "the fixture: Samhain needs no tech");
        assert_eq!(super::super::production(&ai, &g, captured, 0), None, "barbarians loosed on the world are not for us");
        g.team_set_has_tech(team, d.t::<TechType>("TECH_FANATICISM"), true, Some(US), false, false);
        assert!(g.city_can_create(captured, stir, false, false) && !g.city_can_create(home, stir, false, false));
        assert_eq!(super::super::production(&ai, &g, captured, 0), Some(Choice::Create(stir)), "Drifa");
        assert_ne!(super::super::production(&ai, &g, home, 0), Some(Choice::Create(stir)), "no Illian city");
        g.team_set_has_tech(team, d.t::<TechType>("TECH_PHILOSOPHY"), true, Some(US), false, false);
        assert_eq!(super::super::production(&ai, &g, captured, 0), Some(Choice::Create(hand)), "the cheaper first");
        // Broke: research under 40%.
        g.players[US].commerce_percent[CommerceType::COMMERCE_RESEARCH.idx()] = 20;
        g.players[US].commerce_percent[CommerceType::COMMERCE_CULTURE.idx()] = 0;
        assert!(crate::production::financial_trouble(&g, US));
        assert_eq!(super::super::production(&ai, &g, captured, 0), None, "broke");
    }

    /// Leaves project `pr` exactly `turns` turns of city `c`'s production from done.
    fn takes(g: &mut Game, c: CityId, pr: ProjectType, turns: i32) {
        let needed = g.city_production_needed_project(c, pr);
        let mut left = 0;
        loop {
            g.cities[c].project_production[pr] = needed - left;
            if g.city_production_turns_left_project(c, pr, 0) >= turns {
                break;
            }
            left += 1;
        }
        assert_eq!(g.city_production_turns_left_project(c, pr, 0), turns);
    }

    /// The Ascension is built at a pace no other ritual is, and while broke, but only in time.
    #[test]
    fn the_ascension_is_built_slow_or_broke_but_in_time() {
        let mut g = game(None);
        let d = g.d;
        g.player_found(US, 4, 5);
        let c = g.players[US].cities[0];
        let ascension = d.t::<ProjectType>("PROJECT_ASCENSION");
        g.team_set_has_tech(g.players[US].team, d.t::<TechType>("TECH_RELIGIOUS_LAW"), true, Some(US), false, false);
        let most = crate::victory::prep_turns(&g) - g.winter_turns() - ASCENSION_MARGIN;
        assert!(most > RITUAL_TURNS, "the fixture: a long time to the end");
        let build = Some(Choice::Create(ascension));
        takes(&mut g, c, ascension, most);
        assert_eq!(ritual(&g, c), build, "slow");
        takes(&mut g, c, ascension, most + 1);
        assert_ne!(ritual(&g, c), build, "too late");
        // Broke: a second city, and research under 40%.
        g.player_init_city(US, 9, 5, true, true);
        g.players[US].commerce_percent[CommerceType::COMMERCE_RESEARCH.idx()] = 20;
        g.players[US].commerce_percent[CommerceType::COMMERCE_CULTURE.idx()] = 0;
        assert!(crate::production::financial_trouble(&g, US));
        takes(&mut g, c, ascension, 10);
        assert_eq!(ritual(&g, c), build, "broke");
    }

    /// For the last quarter of the winter's clock Auric leaves his stack and goes home, and stays there.
    #[test]
    fn auric_goes_home_for_the_end() {
        let mut g = game(None);
        g.player_found(US, 4, 5);
        g.player_found(THEM, 15, 5);
        let c = g.players[US].cities[0];
        g.ev_project_built(c, g.d.t::<ProjectType>("PROJECT_ASCENSION"));
        let auric = g.winter().unwrap().auric;
        g.unit_set_xy(auric, 8, 5, false);
        let warrior = g.player_init_unit(US, g.d.t::<UnitType>("UNIT_WARRIOR"), 8, 5, None, None);
        g.unit_join_group(warrior, g.units[auric].group, false);
        assert_eq!(auric_home(&g, US), None, "a long time to go");
        g.setup.game_turn += g.winter_turns() - g.winter_turns() / 4;
        g.elapsed_game_turns = g.setup.game_turn;
        let home = g.city_plot(c);
        assert_eq!(auric_home(&g, US), Some((auric, home)));
        let ai = Ai::new();
        let mut v = View::new(&g, US);
        Illians.turn(&ai, &mut g, &mut v);
        let grp = g.units[auric].group.unwrap();
        assert_eq!(g.groups[grp].units, [auric]);
        assert!(Illians.unit(&ai, &mut g, &mut v, grp, auric));
        let (x, y) = g.map.xy(g.unit_plot(auric));
        assert!(g.plot_distance(x, y, 4, 5) < 4, "on his way: ({x}, {y})");
        g.unit_set_xy(auric, 4, 5, false);
        assert!(Illians.unit(&ai, &mut g, &mut v, grp, auric));
        assert_eq!(g.unit_plot(auric), home);
    }

    fn plot(g: &Game, x: i32, y: i32) -> PlotIdx {
        g.map.plot_xy(x, y).expect("on the map")
    }

    fn war(g: &mut Game) {
        let (a, b) = (g.players[US].team, g.players[THEM].team);
        g.team_declare_war(a, b, false, None);
        assert!(g.teams[a].at_war[b]);
    }

    /// The ritual's gate on a turn it looks (`world_rituals::civ_gate`).
    fn gate(g: &mut Game) -> bool {
        let pr = g.player_world_ritual(US).expect("the Illians' ritual");
        assert_eq!(g.d.projects[pr].base.type_, "PROJECT_RITUAL_FROZEN_PASSAGE");
        g.set_game_turn(10);
        crate::world_rituals::civ_gate(g, US, pr)
    }

    fn target(g: &Game) -> Option<PlotIdx> {
        let candidates = ice::frozen_passage_plots_ok(g, US);
        assert!(!candidates.is_empty(), "water in range");
        frozen_passage_target(g, US, &candidates)
    }

    /// The old AI froze the water by its capital when no rival was overseas.
    #[test]
    fn no_rival_overseas_and_no_war_no_target_and_no_ritual() {
        let mut g = game(None);
        g.player_init_city(US, 5, 5, true, true);
        g.player_init_city(THEM, 14, 5, true, true);
        assert_eq!(target(&g), None);
        assert!(!gate(&mut g));
    }

    #[test]
    fn a_strait_to_an_enemy_is_bridged() {
        let mut g = game(Some((9, 11)));
        let ours = g.player_init_city(US, 5, 5, true, true);
        let theirs = g.player_init_city(THEM, 15, 5, true, true);
        let area = |g: &Game, c: CityId| g.map.plots[g.city_plot(c)].area;
        assert_ne!(area(&g, ours), area(&g, theirs));
        g.players[US].power = 100;
        g.players[THEM].power = 1000;
        assert_eq!(target(&g), None, "at peace with a stronger civilization: nothing");
        assert!(!gate(&mut g));
        war(&mut g);
        let t = target(&g).expect("a bridge");
        assert!(frozen_passage_worth(&g, US, t) >= BRIDGE);
        assert!(gate(&mut g), "the ritual has a use");
        g.set_game_turn(11);
        let pr = g.player_world_ritual(US).unwrap();
        assert!(!crate::world_rituals::civ_gate(&g, US, pr), "not looked at on the other turns");
        let frozen = ice::frozen_passage_plots(&g, t);
        g.plot_freeze_sea_ice(&frozen);
        assert_eq!(area(&g, ours), area(&g, theirs), "one land now");
    }

    #[test]
    fn freezing_the_water_our_city_works_costs() {
        let mut g = game(Some((9, 11)));
        // Our city works x 5..=9: (9, 4..=6) are its water.
        let ours = g.player_init_city(US, 7, 5, true, true);
        g.player_init_city(THEM, 15, 5, true, true);
        war(&mut g);
        let by_us = plot(&g, 10, 5);
        let covers = |g: &Game, t: PlotIdx| ice::frozen_passage_plots(g, t).into_iter().filter(|&q| g.city_plot_index(ours, q).is_some()).count();
        assert!(covers(&g, by_us) > 0);
        let near = frozen_passage_worth(&g, US, by_us);
        assert!(near < MIN_WORTH, "a bridge that freezes our water nets {near}");
        let t = target(&g).expect("a bridge away from our water");
        assert_ne!(t, by_us);
        assert_eq!(covers(&g, t), 0);
        assert!(frozen_passage_worth(&g, US, t) > near);
    }

    /// The strait toward the Bannor at peace: `rival_here` puts a Bannor city on our land too.
    fn peace(rival_here: bool, their_power: i32) -> Option<PlotIdx> {
        let mut g = game(Some((9, 11)));
        g.player_init_city(US, 5, 5, true, true);
        g.player_init_city(THEM, 15, 5, true, true);
        if rival_here {
            g.player_init_city(THEM, 2, 8, true, true);
        }
        g.players[US].power = 100;
        g.players[THEM].power = their_power;
        target(&g)
    }

    #[test]
    fn a_bridge_to_a_civilization_at_peace_only_when_alone_and_no_weaker() {
        assert_eq!(peace(true, 1000), None, "stronger, and a rival on our land");
        assert_eq!(peace(true, 10), None, "a rival on our land");
        assert_eq!(peace(false, 1000), None, "stronger");
        assert!(peace(false, 10).is_some(), "alone on our land, toward a weaker civilization");
    }

    /// The Illians keep their Sea Ice; the Bannor in the same place break theirs, at war only.
    #[test]
    fn the_illians_break_no_ice() {
        let mut g = game(Some((9, 11)));
        g.player_init_city(US, 5, 5, true, true);
        g.player_init_city(THEM, 15, 5, true, true);
        g.plot_freeze_sea_ice(&[plot(&g, 9, 5), plot(&g, 11, 5)]);
        let galley = g.d.t::<UnitType>("UNIT_GALLEY");
        let ours = g.player_init_unit(US, galley, 9, 4, None, None);
        let theirs = g.player_init_unit(THEM, galley, 11, 4, None, None);
        for p in [US, THEM] {
            g.players[p].turn_active = true;
            crate::sea_ice::end_turn(&mut g, p);
        }
        assert_eq!(g.units[theirs].breaking_ice, None, "at peace the ice stays");
        let (us, them) = (g.players[US].team, g.players[THEM].team);
        g.team_meet(us, them, false);
        g.team_declare_war(us, them, false, None);
        for p in [US, THEM] {
            crate::sea_ice::end_turn(&mut g, p);
        }
        assert_eq!(g.units[theirs].breaking_ice, Some(plot(&g, 11, 5)), "the Bannor break it");
        assert_eq!(g.unit_get_immobile_timer(theirs), ice::BREAK_ICE_TURNS, "held while it breaks");
        assert_eq!(g.units[ours].breaking_ice, None, "the Illians keep it");
        assert!(g.map.plots[plot(&g, 9, 5)].sea_ice);
        // The hold ends: the ice by the Bannor is water again.
        g.unit_change_immobile_timer(theirs, -ice::BREAK_ICE_TURNS);
        assert!(g.plot_is_water(plot(&g, 11, 5)) && !g.map.plots[plot(&g, 11, 5)].sea_ice);
    }
}
