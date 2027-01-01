//! Research choice: what a tech is worth to this player now, per turn of research.
//!
//! The value of a tech is the sum of what it unlocks, measured against the player's
//! situation (after C++ `CvPlayerAI::AI_techValue` and FfH's `CvGameUtils.AI_chooseTech`):
//! - improvements our workers could build on the land our cities work, especially those
//!   connecting resources (FfH's "starting resources" logic: Agriculture for wheat, Animal
//!   Husbandry for pigs, Mining for gold and hills ...);
//! - a better city defender or attacker, weighted by the military pressure we see (barbarians
//!   near our cities, wars);
//! - buildings for our cities (happiness weighted up when cities are at their cap), religions
//!   still unfounded (the leader's favorite above all), civics, trade routes, health and
//!   happiness;
//! - the leader's FfH hints (favorite techs, early religion, flavors).
//!
//! The score is value per turn of research, plus a quarter of what the tech leads to, plus
//! the share of the plan's first two goals (`tech_plan`) that falls on the tech's path
//! (`goal_bonus`). Under military pressure without an archer-level city defender, the tech
//! that brings one comes first (`defense_goal`). The finance module's deficit escape
//! (`finance::escape_research`) runs before this choice and replaces it while it applies.

use ffh_core::defs::NUM_CITY_PLOTS;
use ffh_core::game::Game;
use ffh_core::ids::*;
use ffh_data::*;

use crate::decision_log as dlog;
use crate::values::values;
mod unlocks;
pub(crate) use unlocks::can_field;

/// Per-choice snapshot of the player's situation.
struct Ctx {
    team: TeamId,
    num_cities: i32,
    /// Plots in our cities' radii (owned by us or nobody).
    plots: Vec<PlotIdx>,
    /// Improvements that pay a new yield immediately, one per working citizen.
    worked: Vec<ImprovementType>,
    best_defense: i64,
    best_attack: i64,
    /// Military pressure: 1 (peace, no barbarians seen) .. 6.
    pressure: i64,
    civics: crate::empire::CivicChoices,
    rate: i32,
    /// Our landmass is full (see `naval::home_is_full`), or a settler waits in port for a ship.
    home_full: bool,
    /// A first transport would have something to go to (`naval::anything_overseas`): worked out at
    /// the first tech that asks.
    overseas: std::cell::OnceCell<bool>,
    /// One of our ports can already train a ship that carries land units (or we have no port).
    has_transport: bool,
    /// Cities with no building left to build.
    idle_cities: i32,
    /// We know a process (production to research or gold).
    has_process: bool,
    /// Guns vs butter: we cannot build a siege engine yet, and our situation calls for one (an
    /// offensive war on a walled/defended city, and we are at least as strong as a rival).
    siege_want: bool,
    /// The things overseas an army or a settler of ours could go to, by [`sea_targets`]: worked out
    /// at the first tech that asks (few do, and the sites are slow to find).
    sea_targets: std::cell::OnceCell<Vec<i32>>,
}

/// Repeatable land troops we could field with the extra techs, including through
/// a training facility we could build: our own civilization's, or those a captured city of a
/// Tolerant leader trains (`Game::player_offers_unit`). Limited troops have a separate comparison.
fn unit_available(g: &Game, p: PlayerId, u: UnitType, extra: &[TechType]) -> bool {
    repeatable(g, p, u) && can_field(g, p, u, extra)
}

/// The part of [`unit_available`] no tech, building or resource changes.
fn repeatable(g: &Game, p: PlayerId, u: UnitType) -> bool {
    let d = g.d;
    let info = &d.units[u];
    let Some(class) = info.unit_class_type else { return false };
    if info.domain_type != Some(DomainType::DOMAIN_LAND) || info.production_cost <= 0 || info.found {
        return false;
    }
    if info.prereq_religion.is_some() || info.state_religion.is_some() || info.min_level > 0 {
        return false;
    }
    let k = &d.unit_classes[class];
    if info.default_unit_ai_type == Some(UnitAIType::UNITAI_HERO) || k.max_player_instances >= 0 || k.max_global_instances >= 0 || k.max_team_instances >= 0 {
        return false;
    }
    !g.player_is_barbarian(p) && g.player_offers_unit(p, u)
}

fn unit_defense(d: &GameData, info: &UnitInfo) -> i64 {
    if info.attack_rating() <= 0 || !(info.unit_ai_type[UnitAIType::UNITAI_CITY_DEFENSE] || info.unit_ai_type[UnitAIType::UNITAI_ATTACK] || info.unit_ai_type[UnitAIType::UNITAI_CITY_COUNTER]) {
        return 0;
    }
    // (Production's gauge, so a city trains the defender we research: FfH's strength x (100 + city
    // defense), with the first strikes and an archer's shooting.)
    crate::production::type_city_defense(d, info)
}

fn unit_attack(info: &UnitInfo) -> i64 {
    if info.attack_rating() <= 0 || info.only_defensive || !(info.unit_ai_type[UnitAIType::UNITAI_ATTACK] || info.unit_ai_type[UnitAIType::UNITAI_ATTACK_CITY]) {
        return 0;
    }
    // Siege engines are researched as siege (`goal_bonus`), not as attackers.
    if crate::production::siege_engine(info) {
        return 0;
    }
    let base = info.attack_rating() / 10;
    (base * 100 + base * 100 * (info.moves.max(1) - 1) / 4) as i64
}

fn best_military(g: &Game, p: PlayerId, extra: &[TechType]) -> (i64, i64) {
    let mut def = 0;
    let mut att = 0;
    for u in g.d.units.keys() {
        if unit_available(g, p, u, extra) {
            def = def.max(unit_defense(g.d, &g.d.units[u]));
            att = att.max(unit_attack(&g.d.units[u]));
        }
    }
    (def, att)
}

/// [`best_military`] and the units that wait only for a resource `extra` would reveal
/// ([`unlocks::prospected`]: the Arquebus), as if we found it.
fn best_military_if_found(g: &Game, p: PlayerId, extra: &[TechType], known: (i64, i64)) -> (i64, i64) {
    let (mut def, mut att) = known;
    for u in g.d.units.keys() {
        let Some(bonus) = unlocks::prospected(g, p, u, extra) else { continue };
        if repeatable(g, p, u) && unlocks::can_field_with(g, p, u, extra, Some(bonus)) {
            def = def.max(unit_defense(g.d, &g.d.units[u]));
            att = att.max(unit_attack(&g.d.units[u]));
        }
    }
    (def, att)
}

/// A land siege engine ([`crate::production::siege_engine`], the one definition). Its raw combat is
/// low, so `military_value` -- which scores attacker/defender strength -- misses it, yet it is what
/// cracks walls. (An attacker with collateral damage, such as the Berserker, is none.)
fn is_siege_unit(info: &UnitInfo) -> bool {
    info.domain_type == Some(DomainType::DOMAIN_LAND) && info.attack_rating() > 0 && crate::production::siege_engine(info)
}

/// We can already train a siege engine: our civilization's, or one of a city of ours.
fn has_siege(g: &Game, p: PlayerId) -> bool {
    let d = g.d;
    d.units.keys().any(|u| is_siege_unit(&d.units[u]) && g.player_offers_unit(p, u) && g.player_can_train(p, u, false, false, false))
}

/// Guns vs butter (contextual; the user's hunch): a civ wants its siege engine only when it can
/// reasonably contemplate offense -- its campaign is marching on a walled/defended rival city that
/// needs siege to crack (`needed_force().siege > 0`, a target we are at war with or preparing one
/// against, so offence not defence) AND it is decisively stronger than that rival ([the
/// `TOTAL_WAR_RATIO`][crate::diplomacy::TOTAL_WAR_RATIO] power edge diplomacy itself uses to commit
/// to conquest). A civ on the defensive, at parity, or the underdog keeps its research on economy
/// and defence.
///
/// Why the strength gate (the half of the hunch under test): routing *every* offensive civ to
/// siege was measured to raise war conversion (+19% captures per war) but trade too much research
/// (-7% techs by t300), and net power and domination fell -- the research a slow grind spends on
/// siege compounds against it faster than the cracked city pays off. The dominant attacker is the
/// one whose war ends quickly enough for siege to pay, so siege is gated to it. A barbarian target
/// (barbarians do not out-tech anyone) and a weaker/parity rival are left to the economy plan.
fn siege_offense(g: &Game, p: PlayerId) -> bool {
    if g.player_is_barbarian(p) {
        return false;
    }
    let Some(f) = crate::campaign::needed_force(g, p) else { return false };
    if f.siege <= 0 {
        return false;
    }
    let Some(target) = f.target.filter(|&t| !g.team_is_barbarian(t)) else { return false };
    let ours = g.team_get_power(g.players[p].team, true).max(1) as i64;
    let theirs = crate::diplomacy::defensive_power(g, target).max(1);
    ours * 100 / theirs >= crate::diplomacy::TOTAL_WAR_RATIO
}

/// The part of the situation the military terms read: our best soldiers and the pressure we are
/// under. The rest is empty ([`make_ctx`] fills it in).
fn field_ctx(g: &Game, p: PlayerId) -> Ctx {
    let pl = &g.players[p];
    let team = pl.team;
    // Military pressure: barbarian (non-animal) and enemy units seen near our cities.
    let mut seen = 0i64;
    for &u in g.wild_players().iter().flat_map(|&w| &g.players[w].units) {
        let unit = &g.units[u];
        if g.d.units[unit.unit_type].animal {
            continue;
        }
        if pl.cities.iter().any(|&c| g.plot_distance(unit.x, unit.y, g.cities[c].x, g.cities[c].y) <= 8) && crate::view::known_threat(g, p, u) {
            seen += 1;
        }
    }
    let at_war = g.teams.keys().any(|t| t != team && !g.team_is_barbarian(t) && g.teams[t].alive_count > 0 && g.at_war(team, t));
    let pressure = (1 + seen / 2 + if at_war { 3 } else { 0 } + i64::from(g.game_turn() > 25) + i64::from(g.game_turn() > 60)).min(6);
    let mut ctx = Ctx {
        team,
        num_cities: pl.cities.len() as i32,
        plots: Vec::new(),
        worked: Vec::new(),
        best_defense: 0,
        best_attack: 0,
        pressure,
        civics: Default::default(),
        rate: crate::tech_plan::base_rate(g, p),
        home_full: false,
        overseas: Default::default(),
        has_transport: false,
        idle_cities: 0,
        has_process: false,
        siege_want: false,
        sea_targets: Default::default(),
    };
    (ctx.best_defense, ctx.best_attack) = best_military(g, p, &[]);
    ctx
}

fn make_ctx(g: &Game, p: PlayerId) -> Ctx {
    let pl = &g.players[p];
    let mut ctx = field_ctx(g, p);
    for &c in &pl.cities {
        for i in 0..NUM_CITY_PLOTS {
            if let Some(q) = g.city_index_plot(c, i) {
                if g.cities[c].working_plot[i] {
                    ctx.worked.extend(g.map.plots[q].improvement_type);
                }
                let owner = g.map.plots[q].owner;
                if (owner.is_none() || owner == Some(p)) && !ctx.plots.contains(&q) {
                    ctx.plots.push(q);
                }
            }
        }
    }
    ctx.civics = crate::empire::CivicChoices::new(g, p);
    ctx.home_full = crate::naval::home_is_full(g, p) || crate::naval::settler_waits_for_ship(g, p);
    ctx.idle_cities = pl.cities.iter().filter(|&&c| crate::production::nothing_to_build(g, c)).count() as i32;
    ctx.has_process = g.d.processes.iter().any(|pr| pr.tech_prereq.map_or(true, |t| g.team_is_has_tech(ctx.team, Some(t))));
    // A transport one of our ports can train (the rules' check, as production's): the
    // Trireme also needs Bronze Working and copper, so Sailing alone left copper-less civs
    // believing they had one while their settlers waited in port. No port: nothing to ship.
    let ports: Vec<CityId> = pl.cities.iter().copied().filter(|&c| crate::naval::is_coastal_city(g, c)).collect();
    ctx.has_transport = ports.is_empty()
        || g.d.units.keys().any(|u| crate::naval::is_transport_type(&g.d.units[u]) && ports.iter().any(|&c| g.city_offers_unit(c, u) && g.city_can_train(c, u, false, false, false, false)));
    // Guns vs butter: computed once per research choice (siege_offense does pathfinding via
    // needed_force). has_siege short-circuits, so a civ that can already build siege never runs the
    // offensive check.
    ctx.siege_want = !has_siege(g, p) && siege_offense(g, p);
    ctx
}

/// What only the followers of `faith` may use, in civic points (a point a turn, as
/// `empire::civic_value`): its civics over the best other civic of their category, its soldiers,
/// priests and heroes over those we have, its buildings in the cities it has reached. What a
/// technology still blocks counts by how soon we could have it ([`faith_share`]). `empire::religion`
/// compares the religions we could adopt by it.
pub(crate) fn faith_value(g: &Game, p: PlayerId, faith: ReligionType) -> i32 {
    let ctx = field_ctx(g, p);
    let share = |techs: &[TechType]| faith_share(g, p, faith, ctx.rate, techs).0;
    let civics = crate::empire::CivicChoices::of_faith(g, p, faith, |t| share(&[t]));
    let content = unlocks::faith(g, p, &ctx, faith) / crate::valuation::CIVIC_POINT;
    crate::trace!(g, p, "  {} allows civics {}, units and buildings {}", g.d.religions[faith].base.type_, civics, content);
    civics + content
}

/// The share of its worth (percent) a thing that needs `techs` has now: all of it with every one
/// known, half when they take the horizon to research, none past twice that or when they can never
/// be; and the missing techs. A technology that needs `faith` itself (the Infernal Pact) counts as
/// open.
fn faith_share(g: &Game, p: PlayerId, faith: ReligionType, rate: i32, techs: &[TechType]) -> (i32, Vec<TechType>) {
    let team = g.players[p].team;
    let mut need: Vec<TechType> = Vec::new();
    for &t in techs {
        if g.team_is_has_tech(team, Some(t)) || need.contains(&t) {
            continue;
        }
        let info = &g.d.techs[t];
        let mut steps = vec![t];
        if info.prereq_religion == Some(faith) {
            // The path to what comes before it: the rules bar the technology itself for now.
            let mut before = info.prereq_and_techs.clone();
            if !info.prereq_or_techs.iter().any(|&o| g.team_is_has_tech(team, Some(o))) {
                let left = |&o: &TechType| crate::tech_plan::path(g, p, o).map_or(i64::MAX, |x| x.left);
                before.extend(info.prereq_or_techs.iter().copied().min_by_key(|o| (left(o), *o)));
            }
            for b in before {
                let Some(path) = crate::tech_plan::path(g, p, b) else { return (0, need) };
                steps.extend(path.techs);
            }
        } else {
            let Some(path) = crate::tech_plan::path(g, p, t) else { return (0, need) };
            steps = path.techs;
        }
        for s in steps {
            if !need.contains(&s) {
                need.push(s);
            }
        }
    }
    let left: i64 = need.iter().map(|&t| crate::tech_plan::effective_left(g, p, t)).sum();
    let turns = left / rate.max(1) as i64;
    let h = crate::valuation::horizon(g) as i64;
    (if turns > 2 * h { 0 } else { (100 * h / (h + turns)) as i32 }, need)
}

/// Value added to a tech our victory goal needs, and the research turns it is charged at most.
/// Known techs (cards not counted) from which the AI's "early game" is over: the leader's early
/// tech hints stop, and animal training buildings lose their worth. In AI games the tree's late
/// techs began at about this count.
pub(crate) const LATE_GAME_TECHS: usize = 36;

/// Has `p`'s team left the early game ([`LATE_GAME_TECHS`] known techs, cards not counted)?
pub(crate) fn late_game(g: &Game, p: PlayerId) -> bool {
    let d = g.d;
    let t = g.players[p].team;
    d.techs.keys().filter(|&x| g.teams[t].has_tech[x] && d.techs[x].card.is_none()).count() >= LATE_GAME_TECHS
}

const GOAL_TECH_BONUS: i64 = 4000;
const GOAL_TECH_TURNS: i64 = 15;

pub fn choose(g: &Game, p: PlayerId) -> Option<TechType> {
    let team = g.players[p].team;
    // A Rush probe researches toward a stronger attacker (probes.rs).
    if let Some(t) = crate::ext::research(g, p) {
        dlog::forced(g, p, "tech", "", &g.d.techs[t].base.type_, "override");
        return Some(t);
    }
    let ctx = make_ctx(g, p);
    let trace_tech = crate::trace_on(p) && std::env::var("FFH_AI_TRACE_TECH").is_ok();
    // City defense before all else, whatever the plan or a goal's bonus says.
    if let Some(t) = defense_goal(g, p, &ctx) {
        crate::trace!(g, p, "research {} (defense goal: pressure {}, best defender {})", g.d.techs[t].base.type_, ctx.pressure, ctx.best_defense);
        g.tel_decision(p, "research", &g.d.techs[t].base.type_, "defense_goal", 0, String::new);
        dlog::forced(g, p, "tech", "", &g.d.techs[t].base.type_, "defense_goal");
        return Some(t);
    }
    dlog::begin(g, p, "tech", ""); // (the goals below name their bonuses)
    let bonus = goal_bonus(g, p, &ctx, trace_tech);
    // victory-pursuit: the techs our victory goal needs (victory.rs), beelined on top of the plan.
    let victory_plan = crate::victory::plan_ours(g, p);
    let goal_techs = crate::victory::goal_techs(g, p, &victory_plan);
    // A lifeboat of our own has a date (the timer's end), and its estimate counts all our
    // research on its path: nothing else is researched meanwhile but a defender for cities in
    // danger (above), the cheapest technology of the path first.
    if crate::victory::prepares(&victory_plan) {
        let next = goal_techs.iter().copied().filter(|&t| g.player_can_research(p, t)).min_by_key(|&t| (crate::tech_plan::effective_left(g, p, t), t));
        if let Some(t) = next {
            crate::trace!(g, p, "research {} (our lifeboat's path)", g.d.techs[t].base.type_);
            g.tel_decision(p, "research", &g.d.techs[t].base.type_, "victory_goal", 0, String::new);
            dlog::forced(g, p, "tech", "", &g.d.techs[t].base.type_, "lifeboat path");
            return Some(t);
        }
    }
    let mut best: Option<TechType> = None;
    let mut best_score = i64::MIN;
    // Telemetry: every candidate's score, for the runner-ups.
    let mut scored: Vec<(TechType, i64, bool)> = Vec::new();
    for t in g.d.techs.keys() {
        if g.team_is_has_tech(team, Some(t)) || !g.player_can_research(p, t) {
            continue;
        }
        dlog::open("tech");
        let mut value = tech_value(g, p, t, &ctx, &[t]) as i64;
        value += bonus.iter().filter(|b| b.0 == t).map(|b| b.1).sum::<i64>();
        let mut log = dlog::Steps::new("tech", value);
        // Lookahead: a share of what the techs this one leads to are worth.
        for &child in &values(g.d).tech_children[t] {
            if !g.team_is_has_tech(team, Some(child)) && g.player_can_ever_research(p, child) {
                // An alternative prerequisite already satisfied does not make this
                // tech a gateway. Never count a second route to an open child.
                let next = &g.d.techs[child];
                if !next.prereq_and_techs.contains(&t) && next.prereq_or_techs.iter().any(|&o| g.team_is_has_tech(team, Some(o))) {
                    continue;
                }
                // A better unit one step further (Mining -> Bronze Working) counts in part.
                let or_ok = g.d.techs[child].prereq_or_techs.is_empty() || g.d.techs[child].prereq_or_techs.iter().any(|&o| o == t || g.team_is_has_tech(team, Some(o)));
                if or_ok {
                    let others_known = g.d.techs[child].prereq_and_techs.iter().all(|&a| a == t || g.team_is_has_tech(team, Some(a)));
                    if others_known {
                        let pair = [t, child];
                        // (A child's own terms are not this tech's: they are its lookahead.)
                        let unlocked = dlog::aside(|| unlocks::civics(&ctx, child, &[t]) + unlocks::buildings(g, p, child, &pair, false)
                            + unlocks::weapons(g, p, &ctx, child)
                            + unlocks::specialists(g, p, &ctx, child, &pair, false));
                        let child_value = dlog::aside(|| tech_value_static(g, p, child) + builds_value(g, p, child, &ctx)) + unlocked;
                        value += i64::from(with_flavor(g, p, child, child_value)) / 4;
                        value += military_value(g, p, &ctx, &[t, child]) as i64 / 2 - military_value(g, p, &ctx, &[t]) as i64 / 2;
                    }
                }
            }
        }
        log.at("lookahead", value);
        let left = crate::tech_plan::effective_left(g, p, t);
        let mut turns = left / ctx.rate as i64;
        // Once the ending has a known date, prefer techs that can still pay off.
        // The special victory and emergency orders keep their own priorities.
        if let Some(limit) = g.armageddon_turns_left() {
            if !goal_techs.contains(&t) && left > i64::from(limit) * i64::from(ctx.rate) {
                value /= 8;
            }
        }
        log.at("too_late_for_the_ending", value);
        if goal_techs.contains(&t) {
            // A beeline: worth more, and a long research no longer counts against it.
            value = value * 2 + GOAL_TECH_BONUS;
            turns = turns.min(GOAL_TECH_TURNS);
        }
        log.at("victory_goal", value);
        dlog::option("tech", "", &g.d.techs[t].base.type_, value, dlog::Rate::per(1000, turns + 4), "");
        let score = value * 1000 / (turns + 4);
        if g.telemetry.on() {
            scored.push((t, score, goal_techs.contains(&t)));
        }
        if trace_tech {
            crate::trace!(g, p, "  tech {} value {} turns {} score {}", g.d.techs[t].base.type_, value, turns, score);
        }
        if score > best_score {
            best_score = score;
            best = Some(t);
        }
    }
    if let Some(t) = best {
        dlog::pick(g, p, "tech", "", &g.d.techs[t].base.type_, if goal_techs.contains(&t) { "victory_goal" } else { "value" });
        crate::trace!(g, p, "research {} (score {})", g.d.techs[t].base.type_, best_score);
        if g.telemetry.on() {
            let goal = scored.iter().any(|&(s, _, goal)| s == t && goal);
            scored.sort_by_key(|&(s, score, _)| (std::cmp::Reverse(score), s));
            let alts = || ffh_core::telemetry::tel_alts(scored.iter().take(4).map(|&(s, score, _)| (g.d.techs[s].base.type_.as_str(), score)));
            g.tel_decision(p, "research", &g.d.techs[t].base.type_, if goal { "victory_goal" } else { "value" }, best_score, alts);
        }
    }
    best
}

/// Goal-directed research: the plan's value, shared along the path to a goal.
const PLAN_VALUE: i64 = 6000;
/// The least the plan adds per turn of a path step (scores are value * 1000 / (turns + 4)), so
/// that long early paths (a 500-beaker religion at 12 beakers a turn) still lead.
const PLAN_FLOOR_PER_TURN: i64 = 150;
/// Goals that get a bonus at a time, and the second one's weight (percent).
const PLAN_GOALS: usize = 2;
const SECOND_GOAL_PCT: i64 = 50;

/// City defense before the plan: under this military pressure or more (barbarians near our
/// cities after turn 60, or a war)...
const DEFENSE_PRESSURE: i64 = 4;
/// ... while the best city defender we could train is below this (`unit_defense`: an archer,
/// DEF 30 x5/3 for shooting, +25% in cities and a first strike, is 687; warriors 375, axemen 400,
/// javelin throwers 550), the cheapest researchable tech that brings one is researched next.
const DEFENSE_MIN: i64 = 600;
/// The tech to research first for city defense ([`DEFENSE_PRESSURE`], [`DEFENSE_MIN`]): usually
/// Archery. The plan's tier-2 military goal can be satisfied without a city defender (Bronze
/// Working without copper, Hunting, Horseback Riding; some leaders' favorite is Festivals), and
/// measured, established civs without archers were then lost to the barbarians mid-game.
fn defense_goal(g: &Game, p: PlayerId, ctx: &Ctx) -> Option<TechType> {
    if ctx.pressure < DEFENSE_PRESSURE || ctx.best_defense >= DEFENSE_MIN {
        return None;
    }
    let mut best: Option<(TechType, i32)> = None;
    for t in g.d.techs.keys() {
        if g.team_is_has_tech(ctx.team, Some(t)) || !g.player_can_research(p, t) {
            continue;
        }
        if best_military(g, p, &[t]).0 < DEFENSE_MIN {
            continue;
        }
        let left = g.team_get_research_left(ctx.team, t).max(1);
        if best.map_or(true, |(_, l)| left < l) {
            best = Some((t, left));
        }
    }
    best.map(|(t, _)| t)
}

/// Siege comes after [`defense_goal`] but before the economy plan for a civ that can contemplate
/// offense ([`siege_offense`]): its score is what the nearest step toward
/// our siege engine is worth whatever its cost, so the civ beelines it -- below defense (survival
/// first), above ordinary economy techs (plan steps score a few hundred thousand).
const SIEGE_SCORE: i64 = 1_500_000;

/// The grand plan's techs (a spike's attacker, the peak's, its faith's): as siege.
const SPIKE_SCORE: i64 = 1_500_000;

/// A settler waits in port for a ship none of our ports can train: the nearest step toward one
/// is researched next (below defense, as siege). It is a few hundred beakers (Optics for the
/// Caravel), and without it the settler idled in port for up to 150 turns.
const TRANSPORT_SCORE: i64 = 1_500_000;
/// The pull of a held card's needs (`goal_bonus`): about the siege goal's.
const CARD_SCORE: i64 = 1_500_000;

/// The nearest researchable step toward the transport one of our ports could train soonest (the
/// research left on the path to all of its techs). Types whose resources no port of ours has are
/// left out: a civ without copper needs Optics for the Caravel, not the Trireme.
fn transport_step_tech(g: &Game, p: PlayerId) -> Option<TechType> {
    let d = g.d;
    let ports: Vec<CityId> = g.players[p].cities.iter().copied().filter(|&c| crate::naval::is_coastal_city(g, c)).collect();
    let mut best: Option<(i64, TechType)> = None;
    for u in d.units.keys() {
        let info = &d.units[u];
        if !crate::naval::is_transport_type(info) || info.production_cost <= 0 || !g.player_offers_unit(p, u) {
            continue;
        }
        if info.prereq_building.is_some() || info.prereq_religion.is_some() {
            continue;
        }
        let resources = |c: CityId| {
            info.prereq_and_bonus.map_or(true, |b| g.city_has_bonus(c, b)) && (info.prereq_or_bonuses.is_empty() || info.prereq_or_bonuses.iter().any(|&b| g.city_has_bonus(c, b)))
        };
        if !ports.iter().any(|&c| g.city_offers_unit(c, u) && resources(c)) {
            continue;
        }
        let Some(techs) = unit_path(g, p, info) else { continue };
        let left: i64 = techs.iter().map(|&t| crate::tech_plan::effective_left(g, p, t)).sum();
        let Some(step) = techs.iter().copied().find(|&t| g.player_can_research(p, t)) else { continue };
        if best.map_or(true, |(l, _)| left < l) {
            best = Some((left, step));
        }
    }
    best.map(|(_, t)| t)
}

/// The techs we lack for a unit of type `info`, those on the way to them included, or `None` if one
/// can never be researched.
fn unit_path(g: &Game, p: PlayerId, info: &UnitInfo) -> Option<Vec<TechType>> {
    let mut techs: Vec<TechType> = Vec::new();
    for &t in info.prereq_and_tech.iter().chain(info.prereq_and_techs.iter()) {
        for pt in crate::tech_plan::path(g, p, t)?.techs {
            if !techs.contains(&pt) {
                techs.push(pt);
            }
        }
    }
    Some(techs)
}

/// The first researchable tech on the path to the siege engine the least research away (our
/// civilization's before that of a captured city of ours on a tie): the Catapult's Construction, not
/// the Cannon's Blasting Powder. `None` when we have an engine's techs already, or there is no
/// engine to research.
fn siege_step_tech(g: &Game, p: PlayerId) -> Option<TechType> {
    let d = g.d;
    let civ = g.player_get_civilization_type(p)?;
    let mut engines: Vec<UnitType> = d.units.keys().filter(|&u| is_siege_unit(&d.units[u]) && d.units[u].production_cost > 0 && g.player_offers_unit(p, u)).collect();
    // Our civilization's first (a stable sort: each part in the order of the types).
    engines.sort_by_key(|&u| d.units[u].unit_class_type.and_then(|cl| d.civ_unit(civ, cl)) != Some(u));
    let mut best: Option<(i64, TechType)> = None;
    for u in engines {
        let Some(techs) = unit_path(g, p, &d.units[u]) else { continue };
        if techs.is_empty() {
            return None;
        }
        let left: i64 = techs.iter().map(|&t| crate::tech_plan::effective_left(g, p, t)).sum();
        let Some(step) = techs.iter().copied().find(|&t| g.player_can_research(p, t)) else { continue };
        if best.map_or(true, |(l, _)| left < l) {
            best = Some((left, step));
        }
    }
    best.map(|(_, t)| t)
}

/// Goal-directed research (`tech_plan`): the researchable techs on the path to the first two
/// unmet goals share the goal's value (its own value plus [`PLAN_VALUE`]) by their share of the
/// path's research time (turns + 4, as in the score), so each step scores as researching the
/// whole path would; a cheap gateway (Ancient Chants before Education) inherits the goal's value
/// per turn. The plan's part is at least [`PLAN_FLOOR_PER_TURN`] per turn of the step. The
/// situational terms of `tech_value` (military pressure, transports, processes) are not scaled
/// down: they still win when they are large. ([`choose`] asks [`defense_goal`] first.)
fn goal_bonus(g: &Game, p: PlayerId, ctx: &Ctx, trace: bool) -> Vec<(TechType, i64)> {
    let rate = ctx.rate as i64;
    let mut out: Vec<(TechType, i64)> = Vec::new();
    // Guns vs butter (contextual, the user's hunch): a civ that can contemplate offense beelines
    // its siege engine (below defense, above the economy plan). military_value misses siege, so
    // this routes the civ toward it one researchable step at a time; a defensive or weaker civ
    // (siege_want=false) is untouched and keeps its research on economy and defence.
    if ctx.siege_want {
        if let Some(t) = siege_step_tech(g, p) {
            let turns = crate::tech_plan::effective_left(g, p, t) / rate;
            out.push((t, SIEGE_SCORE * (turns + 4) / 1000));
            dlog::ahead("tech", "", &g.d.techs[t].base.type_, "siege_goal", SIEGE_SCORE * (turns + 4) / 1000);
            if trace {
                crate::trace!(g, p, "  siege goal {} (want offense)", g.d.techs[t].base.type_);
            }
        }
    }
    // The grand plan's techs: the cheapest step.
    let step = crate::grand_plan::techs(g, p).into_iter().filter(|&t| g.player_can_research(p, t)).min_by_key(|&t| (crate::tech_plan::effective_left(g, p, t), t));
    if let Some(t) = step {
        let turns = crate::tech_plan::effective_left(g, p, t) / rate;
        out.push((t, SPIKE_SCORE * (turns + 4) / 1000));
        if trace {
            crate::trace!(g, p, "  spike goal {}", g.d.techs[t].base.type_);
        }
    }
    // A settler waiting in port for a ship nobody can build: the nearest step toward a transport. (A
    // ship of ours that takes no settlers, such as the invasion's, is none for it. One on another
    // sea still counts here: the way is not searched.)
    let ship = || g.players[p].units.iter().any(|&u| crate::naval::takes_settlers(g, u));
    if !ctx.has_transport && crate::naval::settler_waits_for_ship(g, p) && !ship() {
        if let Some(t) = transport_step_tech(g, p) {
            let turns = crate::tech_plan::effective_left(g, p, t) / rate;
            out.push((t, TRANSPORT_SCORE * (turns + 4) / 1000));
            dlog::ahead("tech", "", &g.d.techs[t].base.type_, "transport_goal", TRANSPORT_SCORE * (turns + 4) / 1000);
            if trace {
                crate::trace!(g, p, "  transport goal {} (a settler waits in port)", g.d.techs[t].base.type_);
            }
        }
    }
    // A great person holds a card whose needs we lack (docs/DECKS.md): the card is worth a great
    // person, so its needs pull research, one researchable step at a time.
    for t in crate::ext::research_needs(g, p) {
        if g.player_can_research(p, t) {
            let turns = crate::tech_plan::effective_left(g, p, t) / rate;
            out.push((t, CARD_SCORE * (turns + 4) / 1000));
            dlog::ahead("tech", "", &g.d.techs[t].base.type_, "card_goal", CARD_SCORE * (turns + 4) / 1000);
            if trace {
                crate::trace!(g, p, "  card goal {} (a great person holds its card)", g.d.techs[t].base.type_);
            }
        }
    }
    let mut n = 0;
    let mut goals = crate::tech_plan::goals(g, p);
    let slot = goals.iter().position(|goal| goal.stage == "magic").unwrap_or(goals.len());
    let upgrade = if slot < PLAN_GOALS && !g.player_is_barbarian(p) { unlocks::follow_up(g, p, ctx) } else { None };
    if let Some((tech, _)) = upgrade.filter(|&(t, _)| !goals.iter().any(|goal| goal.tech == t)) {
        goals.insert(slot, crate::tech_plan::Goal { tech, stage: "field-upgrade" });
    }
    for goal in goals {
        if n >= PLAN_GOALS {
            break;
        }
        let Some(path) = crate::tech_plan::path(g, p, goal.tech) else { continue };
        let weight = if n == 0 { 100 } else { SECOND_GOAL_PCT };
        let own = tech_value(g, p, goal.tech, ctx, &path.techs) as i64;
        let turns: Vec<i64> = path.techs.iter().map(|&t| crate::tech_plan::effective_left(g, p, t) / rate).collect();
        let path_turns: i64 = turns.iter().sum();
        for (i, &t) in path.techs.iter().enumerate() {
            if !g.player_can_research(p, t) {
                continue;
            }
            // The goal itself already counts its own value.
            let own_share = if t == goal.tech { 0 } else { own * (turns[i] + 4) / (path_turns + 4) };
            // An optional field upgrade earns priority in proportion to what the
            // army gains. It never gets the guaranteed floor of an opening goal.
            let plan_share = if let Some((_, benefit)) = upgrade.filter(|&(t, _)| t == goal.tech && goal.stage == "field-upgrade") {
                benefit.min(PLAN_VALUE) * (turns[i] + 4) / (path_turns + 4)
            } else {
                (PLAN_VALUE * (turns[i] + 4) / (path_turns + 4)).max(PLAN_FLOOR_PER_TURN * (turns[i] + 4))
            };
            out.push((t, (own_share + plan_share) * weight / 100));
            dlog::ahead("tech", "", &g.d.techs[t].base.type_, "plan", plan_share * weight / 100);
            dlog::ahead("tech", "", &g.d.techs[t].base.type_, "plan_goal_worth", (own_share + plan_share) * weight / 100 - plan_share * weight / 100);
        }
        if trace {
            crate::trace!(
                g,
                p,
                "  goal {} ({}) value {} path {} beakers {} turns {} (pressure {})",
                g.d.techs[goal.tech].base.type_,
                goal.stage,
                own,
                path.techs.iter().map(|&t| g.d.techs[t].base.type_.trim_start_matches("TECH_")).collect::<Vec<_>>().join(","),
                path.left,
                path_turns,
                ctx.pressure
            );
        }
        n += 1;
    }
    out
}

/// The plots a tech's improvements are counted on ([`builds_value`]): the best few, what a
/// worker improves before the next tech.
const LAND_PLOTS: usize = 6;
/// The weight of a tech's improvements on those plots. It must compete with the plan
/// ([`PLAN_VALUE`]): at 3 a pasture on a pig (about 200 a plot) was worth a few hundred against
/// the plan's 6000, so Agriculture and Animal Husbandry came after the plan's whole list while the
/// workers waited (docs/AI.md, "Research"; measured 2026-12-05 at 36 against 3).
const LAND_WEIGHT: i32 = 36;

/// What connecting `bonus` is worth to `p`, on the yields' scale of [`builds_value`].
fn resource_worth(g: &Game, p: PlayerId, bonus: BonusType) -> i32 {
    let any = if g.player_bonus_is_useless(p, bonus) { 0 } else { 60 };
    any + g.player_ai_bonus_val(p, bonus, 1).min(400) / 2
}

/// The worth of the resources of ours that `t` makes count (a resource reaches the cities only
/// with its `tech_city_trade`: Philosophy for Incense), one entry a plot: those an improvement or
/// a city connects already, or that a build we know connects. The weapon metals are left to
/// [`unlocks::weapons`], the mana deposits to `mana::tech_value`.
fn traded_resources(g: &Game, p: PlayerId, t: TechType, ctx: &Ctx) -> Vec<i32> {
    let d = g.d;
    let known = |x: Option<TechType>| x.map_or(true, |x| g.team_is_has_tech(ctx.team, Some(x)));
    let rules = &d.defines;
    let metals = [rules.weapon_req_bonus_tier1, rules.weapon_req_bonus_tier2, rules.weapon_req_bonus_tier3];
    let mut out = Vec::new();
    for &q in &ctx.plots {
        let plot = &g.map.plots[q];
        let Some(bonus) = plot.bonus_type else { continue };
        let info = &d.bonuses[bonus];
        if plot.owner != Some(p) || info.tech_city_trade != Some(t) || info.tech_free.is_some() || !known(info.tech_reveal) || metals.iter().any(|&m| opt_from_i32::<BonusType>(m) == Some(bonus)) {
            continue;
        }
        let connects = |imp: ImprovementType| d.improvements[imp].improvement_bonus[bonus].bonus_trade;
        let connected = plot.plot_city.is_some()
            || plot.improvement_type.is_some_and(connects)
            || d.builds.iter().any(|b| b.improvement.is_some_and(|imp| connects(imp) && known(b.tech_prereq) && g.plot_can_have_improvement(q, imp, Some(ctx.team), false)));
        if connected {
            out.push(resource_worth(g, p, bonus));
        }
    }
    out
}

/// Improvements unlocked by `t`: value of building them on our land, a resource's worth included
/// where `t` is not too early for it (its `tech_city_trade`; the tech that comes last has it,
/// [`traded_resources`]). An improvement our workers may not build yet (`workers::build_open`: no
/// Workshop before Guilds without Fallow, no Windmill under Arete) counts for the tech that opens it,
/// not for the one it is named by. The mana deposits `t` makes count are valued apart (`mana::tech_value`;
/// no improvement can stand on them).
fn builds_value(g: &Game, p: PlayerId, t: TechType, ctx: &Ctx) -> i32 {
    let d = g.d;
    let mut total = crate::mana::tech_value(g, p, t);
    let mut log = dlog::Steps::new("tech", 0);
    log.at("mana", total);
    let research = crate::economy::spend_pct(g, p);
    let yw = crate::valuation::eaten_weights(g, p, [20, 15, if research < 50 { 9 * (200 - 2 * research) / 100 } else { 9 }]);
    // Existing farms, mines, workshops etc. gain the tech's yield immediately.
    // No worker time or access to a newly revealed resource is needed.
    for &imp in &ctx.worked {
        let delta = &d.improvements[imp].tech_yield_changes[t];
        total += delta.iter().zip(yw).map(|(y, w)| y * w).sum::<i32>() * LAND_WEIGHT;
    }
    log.at("worked_yields", total);
    for b in d.builds.keys() {
        let binfo = &d.builds[b];
        let known = binfo.tech_prereq.map_or(true, |x| g.team_is_has_tech(ctx.team, Some(x)));
        if !known && binfo.tech_prereq != Some(t) || !crate::workers::build_open(g, p, b, Some(t)) || known && crate::workers::build_open(g, p, b, None) {
            continue;
        }
        if binfo.route.is_some() {
            // Roads connect cities (trade, resources) and speed up movement.
            total += 40 * ctx.num_cities.clamp(1, 8);
            log.at("roads", total);
            continue;
        }
        let Some(imp) = binfo.improvement else { continue };
        // A player that ignores food builds no farms (`workers::ai_build_allowed`).
        if g.players[p].ignore_food && binfo.base.type_ == "BUILD_FARM" {
            continue;
        }
        // Improvements that grow (cottages) count their grown form for two thirds.
        let mut last = imp;
        for _ in 0..4 {
            match d.improvements[last].improvement_upgrade {
                Some(next) if next != imp => last = next,
                _ => break,
            }
        }
        // The yields read only known techs: `t`'s own on the improvement come on top.
        let tech_yields = &d.improvements[imp].tech_yield_changes[t];
        let mut gains: Vec<i32> = Vec::new();
        for &q in &ctx.plots {
            let plot = &g.map.plots[q];
            if plot.plot_city.is_some() {
                continue;
            }
            if let Some(cur) = plot.improvement_type.filter(|_| crate::workers::improved(g, q)) {
                // Keep existing improvements (not City Ruins) unless a resource waits for a better one.
                let bonus_waits = plot.bonus_type.is_some_and(|bn| !d.improvements[cur].improvement_bonus[bn].bonus_trade);
                if cur == imp || !bonus_waits {
                    continue;
                }
            }
            if plot.improvement_type == Some(imp) || !g.plot_can_have_improvement(q, imp, Some(ctx.team), false) {
                continue;
            }
            let mut v = 0;
            for y in 0..YieldType::NUM {
                let yt = YieldType::from_usize(y);
                let mut new = g.plot_calculate_improvement_yield_change(q, imp, yt, Some(p), false, false) + tech_yields[y];
                if last != imp {
                    new = (new + 2 * g.plot_calculate_improvement_yield_change(q, last, yt, Some(p), false, false)) / 3;
                }
                let old = plot.improvement_type.map_or(0, |o| g.plot_calculate_improvement_yield_change(q, o, yt, Some(p), false, false));
                v += (new - old) * yw[y];
            }
            if let Some(bonus) = plot.bonus_type {
                let revealed = d.bonuses[bonus].tech_reveal.map_or(true, |rt| g.team_is_has_tech(ctx.team, Some(rt)));
                let traded_now = plot.improvement_type.is_some_and(|o| d.improvements[o].improvement_bonus[bonus].bonus_trade);
                let counts = d.bonuses[bonus].tech_city_trade.map_or(true, |ct| ct == t || g.team_is_has_tech(ctx.team, Some(ct)));
                if revealed && counts && !traded_now && d.improvements[imp].improvement_bonus[bonus].bonus_trade {
                    v += resource_worth(g, p, bonus);
                }
            }
            if v > 0 {
                gains.push(v);
            }
        }
        gains.sort_unstable_by(|a, b| b.cmp(a));
        // A worker improves a handful of plots before the next tech: count the best few.
        total += gains.iter().take(LAND_PLOTS).sum::<i32>() * LAND_WEIGHT;
        log.at("improvements", total);
    }
    let mut traded = traded_resources(g, p, t, ctx);
    traded.sort_unstable_by(|a, b| b.cmp(a));
    total += traded.iter().take(LAND_PLOTS).sum::<i32>() * LAND_WEIGHT;
    log.at("traded_resources", total);
    total
}

/// What the disciple a later learner of a founded religion's tech receives is worth: a missionary
/// for a city of ours without the religion. Ad hoc: as much as the leader's favourite tech.
const LATE_DISCIPLE: i32 = 200;

/// [`LATE_DISCIPLE`], if learning `t` gives us a disciple of the founded religion `r` that one of our
/// cities lacks. The Council of Esus's Nightwatch spreads nothing.
fn late_disciple(g: &Game, p: PlayerId, t: TechType, r: ReligionType) -> i32 {
    let pl = &g.players[p];
    if !g.is_religion_founded(r) || pl.agnostic || crate::empire::refuses_religion(g, p, r) {
        return 0;
    }
    let spreads = ffh_core::ffh::events::religion_tech_gift(g.d, t).is_some_and(|(of, u)| of == r && g.d.units[u].religion_spreads[r] > 0);
    if spreads && pl.cities.iter().any(|&c| !g.cities[c].has_religion[r]) { LATE_DISCIPLE } else { 0 }
}

/// Value of `t` without the situational terms (for lookahead).
fn tech_value_static(g: &Game, p: PlayerId, t: TechType) -> i32 {
    let d = g.d;
    let info = &d.techs[t];
    let vals = values(d);
    let unlocks = &vals.tech_unlocks[t];
    let pl = &g.players[p];
    let num_cities = pl.cities.len() as i32;
    let leader = pl.personality_type.map(|l| &d.leader_heads[l]);
    let mut value = 50 + info.ai_weight.min(500) / 5;
    let mut log = dlog::Steps::new("tech", 0);
    log.at("base_and_ai_weight", value);
    if let Some(r) = unlocks.religion {
        if g.religion_can_be_founded(r) && !pl.agnostic && !crate::empire::refuses_religion(g, p, r) {
            // Founding it: the holy city, a free disciple, temples and the religion's civics.
            value += 1500;
            // The leader's favourite 1200 more, another by the leader's liking for it.
            let early = leader.is_some_and(|l| l.favorite_early_religion == Some(r));
            value += if early { 1200 } else { 12 * crate::empire::religion_liking(g, p, r) };
        }
        value += late_disciple(g, p, t, r);
    }
    log.at("found_religion", value);
    if let Some(l) = leader {
        if l.favorite_tech == Some(t) {
            value += 200;
        }
    }
    log.at("favourite_tech", value);
    // (Happiness does nothing in a city that knows no unhappiness.)
    let unhappy = if pl.cities.is_empty() { 1 } else { pl.cities.iter().filter(|&&c| !g.city_is_no_unhappiness(c)).count() as i32 };
    value += info.trade_routes * crate::caravans::route_worth_x100(g, p) / 2 + info.happiness * 80 * unhappy;
    if !pl.ignore_food {
        value += info.health * 50 * num_cities.max(1); // health is only food eaten
    }
    log.at("routes_happiness_health", value);
    value += info.worker_speed_modifier * 2;
    log.at("worker_speed", value);
    value
}

/// A leader's interests scale the benefits the empire can use. Tech flavors are
/// percentage weights. A military label alone used to buy thousands of points.
fn with_flavor(g: &Game, p: PlayerId, t: TechType, value: i32) -> i32 {
    let Some(l) = g.players[p].personality_type else { return value };
    let flavor: i32 = g.d.leader_heads[l].flavor_value.iter().zip(g.d.techs[t].flavor_value.iter()).map(|(a, b)| a * b).sum();
    value + value * (flavor / 100).clamp(-25, 40) / 100
}

/// A better defender / attacker from `techs`, weighted by the pressure we are under. What only a
/// resource the same techs reveal would add counts one part in [`unlocks::PROSPECTING`].
fn military_value(g: &Game, p: PlayerId, ctx: &Ctx, techs: &[TechType]) -> i32 {
    let sure = best_military(g, p, techs);
    let value = soldiers_value(g, ctx, sure);
    let found = best_military_if_found(g, p, techs, sure);
    if found == sure { value } else { value + (soldiers_value(g, ctx, found) - value).max(0) / unlocks::PROSPECTING }
}

/// What the best defender `def` and attacker `att` add to those we have.
fn soldiers_value(g: &Game, ctx: &Ctx, (def, att): (i64, i64)) -> i32 {
    let mut value = 0;
    if def > ctx.best_defense {
        value += ((def - ctx.best_defense) * (150 + 100 * ctx.pressure) / 100) as i32;
    }
    if att > ctx.best_attack {
        value += ((att - ctx.best_attack) * (80 + 60 * ctx.pressure) / 100) as i32;
    }
    // FfH AI_chooseTech "early military beeline": past the first turns, get beyond warriors.
    let tier1 = ctx.best_attack <= 400 && ctx.best_defense <= 400;
    if tier1 && g.game_turn() >= 25 && (def > ctx.best_defense || att > ctx.best_attack) {
        value += 500 + 100 * ctx.pressure as i32;
    }
    value.max(0)
}

/// What each thing a tech's `sea_range_change` brings into our ships' range is worth, and the most
/// for all of them: under the first transport's 1500, which opens the sea at all. Ad hoc.
const SEA_TARGET: i32 = 300;
const SEA_TARGETS_MAX: i32 = 1500;

/// How far at sea (`Game::plot_sea_range`, by the nearest water we have seen next to it) each thing
/// overseas lies that our range keeps us from or not: the city sites (`sites::overseas_sites`), and
/// the coastal cities we have seen of those we are at war with or prepare one against, on
/// landmasses where we have no city (a raid war takes no city). None without a port.
fn sea_targets(g: &Game, p: PlayerId) -> Vec<i32> {
    let team = g.players[p].team;
    if !g.players[p].cities.iter().any(|&c| g.city_is_port(c)) {
        return Vec::new();
    }
    let home: Vec<Option<AreaId>> = g.players[p].cities.iter().map(|&c| g.map.plots[g.city_plot(c)].area).collect();
    let mut targets: Vec<PlotIdx> = crate::sites::overseas_sites_uncached(g, p).into_iter().map(|(q, _)| q).collect();
    let preparing = crate::diplomacy::preparing_target(g, team);
    for o in g.player_ids() {
        let theirs = g.players[o].team;
        if theirs == team || !(g.team_at_full_war(team, theirs) || preparing == Some(theirs)) {
            continue;
        }
        targets.extend(g.players[o].cities.iter().map(|&c| g.city_plot(c)).filter(|&q| g.map.plots[q].revealed[team] && !home.contains(&g.map.plots[q].area)));
    }
    let distance = |q: PlotIdx| {
        let (x, y) = g.map.xy(q);
        (0..DirectionType::NUM)
            .filter_map(|i| g.plot_direction(x, y, DirectionType::from_usize(i)))
            .filter(|&w| g.map.plots[w].revealed[team])
            .filter_map(|w| g.plot_sea_range(team, w))
            .min()
    };
    targets.into_iter().filter_map(distance).collect()
}

/// What the range at sea `t` adds is worth: [`SEA_TARGET`] for each of [`sea_targets`] just beyond
/// the range we have (with the other techs of `path`) that `t` brings into it.
fn sea_range_value(g: &Game, p: PlayerId, t: TechType, ctx: &Ctx, path: &[TechType]) -> i32 {
    let change = g.d.techs[t].sea_range_change;
    if change <= 0 {
        return 0;
    }
    let before = g.team_sea_range(ctx.team) + path.iter().filter(|&&x| x != t).map(|&x| g.d.techs[x].sea_range_change).sum::<i32>();
    let reached = ctx.sea_targets.get_or_init(|| sea_targets(g, p)).iter().filter(|&&s| s > before && s <= before + change).count() as i32;
    (reached * SEA_TARGET).min(SEA_TARGETS_MAX)
}

/// What the first transport is worth to tech `t` (with the other techs of `path`), or to the tech
/// before it: when our landmass is full, no port of ours can train one, and there is something
/// overseas for it to go to (production trains none otherwise).
fn transport_value(g: &Game, p: PlayerId, t: TechType, ctx: &Ctx, path: &[TechType]) -> i32 {
    if !ctx.home_full || ctx.has_transport {
        return 0;
    }
    let d = g.d;
    let vals = values(d);
    let transport_tech = |step: TechType, extra: &[TechType]| {
        vals.tech_unlocks[step].units.iter().any(|&u| {
            crate::naval::is_transport_type(&d.units[u]) && g.player_offers_unit(p, u)
                && can_field(g, p, u, extra)
        })
    };
    let worth = if transport_tech(t, path) {
        1500 + 200 * ctx.num_cities.min(8)
    } else if vals.tech_children[t].iter().any(|&ch| !g.team_is_has_tech(ctx.team, Some(ch)) && g.player_can_ever_research(p, ch) && transport_tech(ch, &[t, ch])) {
        600
    } else {
        return 0;
    };
    if *ctx.overseas.get_or_init(|| crate::naval::anything_overseas(g, p)) { worth } else { 0 }
}

/// What the technology that opens Caravans is worth for the routes it lets us have at once
/// (`caravans::first_routes`): their commerce at the weight of a worked tile's (`builds_value`).
/// Nothing for a technology that opens none, or while the routes would not repay their Caravans
/// (`caravans::repays`).
fn caravan_value(g: &Game, p: PlayerId, t: TechType) -> i32 {
    if g.caravan_unit_type().is_none_or(|u| g.d.units[u].prereq_and_tech != Some(t)) || g.team_is_has_tech(g.players[p].team, Some(t)) {
        return 0;
    }
    let Some((pay_x100, hammers)) = crate::caravans::first_routes(g, p) else { return 0 };
    if !crate::caravans::repays(g, pay_x100, hammers, crate::caravans::REPAY_TURNS) {
        return 0;
    }
    pay_x100 * 9 * LAND_WEIGHT / 100
}

/// What tech `t` is worth to player `p` now, before cost.
fn tech_value(g: &Game, p: PlayerId, t: TechType, ctx: &Ctx, path: &[TechType]) -> i32 {
    let d = g.d;
    let vals = values(d);
    let unlocks = &vals.tech_unlocks[t];
    let pl = &g.players[p];
    let leader = pl.personality_type.map(|l| &d.leader_heads[l]);
    let mut value = tech_value_static(g, p, t);

    // Land improvements and resources.
    value += builds_value(g, p, t, ctx);
    let mut log = dlog::Steps::new("tech", value); // (the two above name their own terms)

    // Open borders with the civs we know.
    let met = g.team_ids().into_iter().filter(|&o| o != ctx.team && !g.team_is_barbarian(o) && g.team_is_alive(o) && !g.team_is_crusade_host(o) && g.teams[ctx.team].has_met[o]).count() as i32;
    if d.techs[t].open_borders_trading {
        value += 60 * met.min(5);
    }
    log.at("open_borders", value);
    value += caravan_value(g, p, t);
    log.at("trade_routes", value);

    value += unlocks::civics(ctx, t, path);
    log.at("civics", value);
    value += unlocks::weapons(g, p, ctx, t);
    log.at("weapons", value);
    value += unlocks::buildings(g, p, t, path, true);
    log.at("buildings", value);
    value += unlocks::specialists(g, p, ctx, t, path, false);
    log.at("unit_upgrades", value);

    // Ships: the first transport (and the tech before it).
    value += transport_value(g, p, t, ctx, path);
    log.at("transport", value);
    value += sea_range_value(g, p, t, ctx, path);
    log.at("sea_range", value);

    // Processes (research, wealth) for cities that have nothing left to build.
    if ctx.idle_cities > 0 && !ctx.has_process && d.processes.iter().any(|pr| pr.tech_prereq == Some(t)) {
        value += 400 * ctx.idle_cities.min(6) + 300;
    }
    log.at("process", value);

    // Military: a better defender / attacker, as pressure demands. (Siege is handled as a
    // goal-directed beeline in `goal_bonus`, since `military_value` misses it -- catapults have low
    // raw combat; their worth is cracking walls.)
    value += military_value(g, p, ctx, &[t]);
    log.at("better_soldiers", value);
    // Bigger squads (Warfare, Military Strategy): every field squad, garrison, commission and city
    // guard cap grows with it, worth more under military pressure.
    if d.techs[t].squad_places_change > 0 {
        value += d.techs[t].squad_places_change * (1200 + 300 * ctx.pressure as i32);
    }
    log.at("squad_places", value);
    // Casters: the first arcane unit.
    if let Some(l) = leader {
        let mage = |u: UnitType, extra: &[TechType]| d.units[u].default_unit_ai_type == Some(UnitAIType::UNITAI_MAGE)
            && g.player_offers_unit(p, u) && can_field(g, p, u, extra);
        if unlocks.units.iter().any(|&u| mage(u, path)) && !d.units.keys().any(|u| mage(u, &[])) {
            value += 150 + l.ai_value_mage.max(0) * 2;
        }
    }
    log.at("first_mage", value);

    // FfH leader hints for the early game.
    if let Some(l) = leader {
        if !late_game(g, p) {
            for fav in [l.favorite_early_tech1, l.favorite_early_tech2, l.favorite_early_tech3] {
                if fav == Some(t) {
                    value += 300;
                }
            }
            log.at("leader_early_tech", value);
            if l.favorite_early_mil_tech == Some(t) {
                value += 150 + 50 * ctx.pressure as i32;
            }
            log.at("leader_early_military_tech", value);
        }
    }
    // (Every term adds to the value: the caster school's comes before content's, `ext::tech_value`.)
    let flavored = with_flavor(g, p, t, value);
    log.at("flavor", flavored);
    let value = crate::magic::school_tech_value(g, p, t, flavored);
    log.at("caster_school", value);
    crate::ext::tech_value(g, p, t, value).max(1) // civ-mechanics, trait-play
}

/// What each of `techs` is worth to `p` now, before cost (`sanity.rs`).
#[cfg(test)]
pub(crate) fn tech_worths(g: &Game, p: PlayerId, techs: &[TechType]) -> Vec<i32> {
    let ctx = make_ctx(g, p);
    techs.iter().map(|&t| tech_value(g, p, t, &ctx, &[])).collect()
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use ffh_core::city::production::Preview;
    use ffh_core::setup::GameSetup;

    fn two_cities() -> Game {
        // Civilizations whose archers defend cities.
        cities_of([("CIVILIZATION_BANNOR", "LEADER_SABATHIEL"), ("CIVILIZATION_ELOHIM", "LEADER_EINION")])
    }

    /// Two civilizations set by hand, each with a city founded by hand; no turn is played.
    pub(crate) fn cities_of(civs: [(&str, &str); 2]) -> Game {
        let d = ffh_data::global();
        let mut setup = GameSetup::standard(d, 2, "WORLDSIZE_SMALL", 7);
        for (i, (civ, leader)) in civs.into_iter().enumerate() {
            setup.players[i].civ = Some(d.t::<CivilizationType>(civ));
            setup.players[i].leader = Some(d.t::<LeaderHeadType>(leader));
        }
        let mut g = Game::new(d, setup);
        g.map_script = std::sync::Arc::new(ffh_core::mapscript::FractalMapScript::default());
        let ai = crate::ai_controller();
        for p in g.player_ids() {
            g.controllers[p] = ai.clone();
        }
        g.autorun = true;
        g.game_init();
        let land: Vec<PlotIdx> = g.map.plot_ids().filter(|&q| !g.plot_is_water(q) && !g.plot_is_impassable(q)).collect();
        for p in g.civ_player_ids().filter(|&p| g.players[p].alive && !g.player_is_barbarian(p)).collect::<Vec<_>>() {
            let q = *land.iter().find(|&&q| g.map.plots[q].owner.is_none() && g.map.plots[q].plot_city.is_none()).expect("free land");
            let (x, y) = g.map.xy(q);
            g.player_init_city(p, x, y, true, true);
        }
        g
    }

    /// The happiness of a building a tech opens (Festivals' Carnival) counts nothing for a player
    /// none of whose cities knows unhappiness, nor a tech's own (Future Tech).
    #[test]
    fn happiness_is_no_reason_for_a_tech_where_no_city_knows_unhappiness() {
        let mut g = two_cities();
        let p = PlayerId(0);
        let d = g.d;
        let c = g.players[p].cities[0];
        let festivals = d.t::<TechType>("TECH_FESTIVALS");
        let carnival = d.t::<BuildingType>("BUILDING_CARNIVAL");
        assert!(d.buildings[carnival].happiness > 0 && g.city_can_construct_after_research(c, carnival, &[festivals]));
        let glad = d.techs.keys().find(|&t| d.techs[t].happiness > 0).expect("a tech with happiness");
        let before = (unlocks::buildings(&g, p, festivals, &[festivals], false), tech_value_static(&g, p, glad));
        g.city_change_no_unhappiness_count(c, 1);
        assert!(unlocks::buildings(&g, p, festivals, &[festivals], false) < before.0);
        assert_eq!(before.1 - tech_value_static(&g, p, glad), d.techs[glad].happiness * 80);
    }

    /// A religion a game option removed is worth nothing to its tech, however early it is.
    #[test]
    fn a_removed_religion_is_no_reason_for_its_tech() {
        let mut g = two_cities();
        let p = PlayerId(0);
        g.players[p].agnostic = false;
        g.players[p].personality_type = None; // (No leader's taste: Sabathiel refuses the Council of Esus.)
        for (tech, option) in [("TECH_HONOR", GameOptionType::GAMEOPTION_NO_RELIGION_5), ("TECH_DECEPTION", GameOptionType::GAMEOPTION_NO_RELIGION_6)] {
            let t = g.d.t::<TechType>(tech);
            let with = tech_value_static(&g, p, t);
            g.setup.options[option] = true;
            assert!(tech_value_static(&g, p, t) <= with - 1500, "{tech}");
        }
    }

    /// A religion the leader refuses is worth nothing to its tech: the tech is worth the same
    /// whether the religion is still to be founded or not.
    #[test]
    fn a_refused_religion_is_no_reason_for_its_tech() {
        let mut g = two_cities();
        let (p, d) = (PlayerId(0), g.d);
        g.players[p].human = false;
        g.players[p].agnostic = false;
        for (religion, tech, refused) in [("RELIGION_COUNCIL_OF_ESUS", "TECH_DECEPTION", true), ("RELIGION_THE_ORDER", "TECH_ORDERS_FROM_HEAVEN", false)] {
            let (r, t) = (d.t::<ReligionType>(religion), d.t::<TechType>(tech));
            assert_eq!(crate::empire::refuses_religion(&g, p, r), refused, "{religion}");
            let open = tech_value_static(&g, p, t);
            g.religion_game_turn_founded[r] = 1;
            assert_eq!(open > tech_value_static(&g, p, t), !refused, "{religion}");
        }
    }

    /// Founded by another, a religion's tech still gives a disciple: it counts while a city of ours
    /// lacks the religion, not for a religion the leader refuses, nor the Nightwatch, which spreads
    /// nothing.
    #[test]
    fn a_later_learner_s_disciple_counts() {
        let mut g = two_cities();
        let (p, d) = (PlayerId(0), g.d);
        g.players[p].human = false;
        g.players[p].agnostic = false;
        for (religion, tech, leader, worth) in [
            ("RELIGION_THE_ORDER", "TECH_ORDERS_FROM_HEAVEN", "LEADER_SABATHIEL", LATE_DISCIPLE),
            ("RELIGION_THE_ASHEN_VEIL", "TECH_CORRUPTION_OF_SPIRIT", "LEADER_SABATHIEL", 0),
            ("RELIGION_COUNCIL_OF_ESUS", "TECH_DECEPTION", "LEADER_CARDITH", 0),
        ] {
            g.players[p].personality_type = Some(d.t::<LeaderHeadType>(leader));
            let (r, t) = (d.t::<ReligionType>(religion), d.t::<TechType>(tech));
            g.religion_game_turn_founded[r] = 1;
            let without = tech_value_static(&g, p, t);
            for c in g.players[p].cities.clone() {
                g.city_set_has_religion(c, r, true, false, false);
            }
            assert_eq!(without - tech_value_static(&g, p, t), worth, "{religion}");
        }
    }

    /// A resource counts only with its trade technology (Incense: Philosophy), so its worth goes
    /// to whichever of Calendar (the Plantation) and Philosophy comes last.
    #[test]
    fn a_resource_is_credited_to_the_tech_that_makes_it_count() {
        let p = PlayerId(0);
        let mut g = crate::testkit::one_landmass_game_with(43, &["CIVILIZATION_BANNOR", "CIVILIZATION_ELOHIM"]);
        let d = g.d;
        g.player_init_city(p, 6, 5, true, true);
        let q = g.map.plot_xy(7, 5).unwrap();
        let (calendar, philosophy) = (d.t::<TechType>("TECH_CALENDAR"), d.t::<TechType>("TECH_PHILOSOPHY"));
        let incense = d.t::<BonusType>("BONUS_INCENSE");
        assert_eq!(d.bonuses[incense].tech_city_trade, Some(philosophy));
        let team = g.players[p].team;
        for t in [calendar, philosophy] {
            g.team_set_has_tech(team, t, false, Some(p), false, false);
        }
        let land = |g: &Game, t: TechType| builds_value(g, p, t, &make_ctx(g, p));
        let bare = land(&g, philosophy);
        g.plot_set_bonus_type(q, Some(incense));
        assert_eq!(land(&g, philosophy), bare, "no Plantation yet: nothing to trade");
        let early = land(&g, calendar);
        g.team_set_has_tech(team, philosophy, true, Some(p), false, false);
        assert!(land(&g, calendar) >= early + 60 * LAND_WEIGHT, "with Philosophy the Plantation brings the resource");
        g.team_set_has_tech(team, philosophy, false, Some(p), false, false);
        g.team_set_has_tech(team, calendar, true, Some(p), false, false);
        assert!(land(&g, philosophy) >= bare + 60 * LAND_WEIGHT, "a Plantation can be built: Philosophy brings the resource");
        g.map.plots[q].improvement_type = Some(d.t::<ImprovementType>("IMPROVEMENT_PLANTATION"));
        assert!(land(&g, philosophy) >= bare + 60 * LAND_WEIGHT, "and so with the Plantation standing");
    }

    /// A technology is worth the whole of what its civic adds to ours: a civic costs no hammers.
    #[test]
    fn a_civics_gain_counts_in_full() {
        let g = two_cities();
        let p = PlayerId(0);
        let mysticism = g.d.t("TECH_MYSTICISM");
        let ctx = make_ctx(&g, p);
        let mut gain = 0;
        ctx.civics.improvements(mysticism, &[], |_, _, v| gain += (v * crate::valuation::CIVIC_POINT).min(unlocks::CIVIC_CAP));
        assert!(gain > 0, "God King over Despotism");
        assert_eq!(unlocks::civics(&ctx, mysticism, &[]), gain);
    }

    #[test]
    fn crusade_only_helps_the_bannor_at_war() {
        let mut g = two_cities();
        let (bannor, elohim) = (PlayerId(0), PlayerId(1));
        let fanaticism = g.d.t("TECH_FANATICISM");
        let value = |g: &Game, p| unlocks::civics(&make_ctx(g, p), fanaticism, &[]);
        assert_eq!(value(&g, bannor), 0);
        let (a, b) = (g.players[bannor].team, g.players[elohim].team);
        g.team_meet(a, b, false);
        g.team_declare_war(a, b, false, None);
        assert_eq!(value(&g, elohim), 0);
        assert!(value(&g, bannor) > 0);
    }

    /// Without Fallow the AI's workers build no Workshop before Guilds, so its worth is Guilds', or
    /// Construction's when that comes last; a Fallow player's Construction has it. A Windmill is
    /// worth nothing under Arete, which bans it.
    #[test]
    fn an_improvement_counts_for_the_tech_that_lets_us_build_it() {
        let p = PlayerId(0);
        let mut g = crate::testkit::one_landmass_game_with(43, &["CIVILIZATION_BANNOR", "CIVILIZATION_ELOHIM"]);
        let d = g.d;
        g.player_init_city(p, 6, 5, true, true);
        let team = g.players[p].team;
        let (construction, guilds, engineering) = (d.t::<TechType>("TECH_CONSTRUCTION"), d.t::<TechType>("TECH_GUILDS"), d.t::<TechType>("TECH_ENGINEERING"));
        for t in [construction, guilds, engineering] {
            g.team_set_has_tech(team, t, false, Some(p), false, false);
        }
        let land = |g: &Game, t: TechType| builds_value(g, p, t, &make_ctx(g, p));
        assert_eq!(land(&g, construction), 0, "no Workshop before Guilds");
        assert_eq!(land(&g, guilds), 0, "no Workshop before Construction");
        g.team_set_has_tech(team, construction, true, Some(p), false, false);
        let opened = land(&g, guilds);
        assert!(opened > 0);
        g.team_set_has_tech(team, construction, false, Some(p), false, false);
        g.team_set_has_tech(team, guilds, true, Some(p), false, false);
        assert_eq!(land(&g, construction), opened, "the later of the two opens the same Workshops");
        g.team_set_has_tech(team, guilds, false, Some(p), false, false);

        let hill = g.map.plot_xy(7, 6).unwrap();
        g.plot_set_plot_type(hill, PlotType::PLOT_HILLS, false);
        assert!(land(&g, engineering) > 0, "a Windmill on the hill");
        let arete = d.t::<CivicType>("CIVIC_ARETE");
        g.player_set_civics(p, d.civics[arete].civic_option_type.unwrap(), Some(arete));
        assert_eq!(land(&g, engineering), 0);

        g.players[p].traits[d.t::<TraitType>("TRAIT_FALLOW")] = true;
        g.players[p].ignore_food = true;
        assert!(land(&g, construction) > 0, "a Fallow player's Workshops");
    }

    /// The Arquebus needs the resource Blasting Powder reveals: the tech counts a third of what it
    /// would add, and all of it once we have the resource.
    #[test]
    fn a_unit_whose_resource_the_tech_reveals_counts_a_third() {
        let mut g = two_cities();
        let d = g.d;
        let p = PlayerId(0);
        let c = g.players[p].cities[0];
        let powder = d.t::<TechType>("TECH_BLASTING_POWDER");
        let gunpowder = d.t::<BonusType>("BONUS_GUNPOWDER");
        let value = |g: &Game| military_value(g, p, &make_ctx(g, p), &[powder]);
        let prospect = value(&g);
        assert!(prospect > 0);
        assert_eq!(best_military(&g, p, &[powder]), best_military(&g, p, &[]), "no city could train it today");
        g.city_change_num_bonuses(c, gunpowder, 1);
        assert_eq!(value(&g) / unlocks::PROSPECTING, prospect);
    }

    /// The same for the Mithril Golem, a hero of the Runes' holy city.
    #[test]
    fn a_hero_whose_resource_the_tech_reveals_counts_a_third() {
        let mut g = two_cities();
        let d = g.d;
        let p = PlayerId(0);
        let c = g.players[p].cities[0];
        let kilmorph = d.t::<ReligionType>("RELIGION_RUNES_OF_KILMORPH");
        g.city_set_has_religion(c, kilmorph, true, false, false);
        g.player_set_last_state_religion(p, Some(kilmorph));
        g.set_holy_city(kilmorph, Some(c), false);
        assert_eq!(g.player_get_state_religion(p), Some(kilmorph));
        g.global_counter = g.global_counter_limit * 3 / 4;
        let mithril = d.t::<TechType>("TECH_MITHRIL_WORKING");
        let value = |g: &Game| unlocks::specialists(g, p, &make_ctx(g, p), mithril, &[mithril], false);
        let prospect = value(&g);
        assert!(prospect > 0);
        g.city_change_num_bonuses(c, d.t::<BonusType>("BONUS_MITHRIL"), 1);
        assert_eq!(value(&g) / unlocks::PROSPECTING, prospect);
    }

    /// Range at sea is worth something only when it brings something into range: an enemy city
    /// across the water, for a player with a port.
    #[test]
    fn range_at_sea_counts_what_it_brings_into_reach() {
        use ffh_core::raid_war::WarKind;
        let (us, them) = (PlayerId(0), PlayerId(1));
        let worth = |home: (i32, i32), theirs: (i32, i32), war: WarKind| {
            let mut g = crate::testkit::two_landmass_game_with(47, &["CIVILIZATION_BANNOR", "CIVILIZATION_ELOHIM"]);
            let d = g.d;
            g.player_init_city(us, home.0, home.1, true, true);
            g.player_init_city(them, theirs.0, theirs.1, true, true);
            crate::testkit::cities_only_where(&mut g, |_, _| false); // (no city site)
            let (ours, enemy) = (g.players[us].team, g.players[them].team);
            let (optics, astronomy) = (d.t::<TechType>("TECH_OPTICS"), d.t::<TechType>("TECH_ASTRONOMY"));
            for t in [optics, astronomy] {
                g.team_set_has_tech(ours, t, false, Some(us), false, false);
            }
            g.team_meet(ours, enemy, false);
            match war {
                WarKind::Raid => g.team_declare_raid(ours, enemy, false),
                WarKind::War => g.team_declare_war(ours, enemy, false, None),
                WarKind::Peace => {}
            }
            assert_eq!(g.at_war(ours, enemy), war != WarKind::Peace);
            assert_eq!(g.team_sea_range(ours), d.defines.sea_range);
            let ctx = make_ctx(&g, us);
            let beyond = sea_targets(&g, us).iter().filter(|&&s| s > d.defines.sea_range).count();
            (beyond, sea_range_value(&g, us, astronomy, &ctx, &[astronomy]), sea_range_value(&g, us, astronomy, &ctx, &[optics, astronomy]))
        };
        // From the port at (2, 3), 7 steps along the north coast, then 2 down the strait.
        assert_eq!(worth((2, 3), (11, 5), WarKind::War), (1, SEA_TARGET, 0), "9 steps: in range with Optics already");
        assert_eq!(worth((2, 3), (11, 5), WarKind::Raid), (0, 0, 0), "a raid war takes no city");
        assert_eq!(worth((2, 3), (11, 5), WarKind::Peace), (0, 0, 0), "at peace");
        assert_eq!(worth((9, 5), (11, 5), WarKind::War), (0, 0, 0), "in range today");
        assert_eq!(worth((5, 5), (11, 5), WarKind::War), (0, 0, 0), "no port");
    }

    /// On a full landmass the first transport counts for its tech only with something overseas to go
    /// to: unknown map, a city site, or another team's coastal city (at peace too), not a vassal's.
    #[test]
    fn a_first_transport_counts_with_something_to_go_to() {
        let (us, them) = (PlayerId(0), PlayerId(1));
        let mut g = crate::testkit::two_landmass_game_with(47, &["CIVILIZATION_BANNOR", "CIVILIZATION_ELOHIM"]);
        let d = g.d;
        crate::testkit::plains_are_sites(&mut g, us);
        g.player_found(us, 9, 5);
        crate::testkit::cities_only_where(&mut g, |_, _| false);
        let (ours, theirs) = (g.players[us].team, g.players[them].team);
        let (sailing, optics) = (d.t::<TechType>("TECH_SAILING"), d.t::<TechType>("TECH_OPTICS"));
        for t in [sailing, optics] {
            g.team_set_has_tech(ours, t, false, Some(us), false, false);
        }
        let plots: Vec<PlotIdx> = g.map.plot_ids().collect();
        for &q in &plots {
            if !g.plot_is_water(q) && g.map.xy(q).0 <= 9 {
                g.plot_set_owner(q, Some(us), false, false);
            }
        }
        let worth = |g: &Game| {
            let ctx = make_ctx(g, us);
            assert!(ctx.home_full && !ctx.has_transport);
            transport_value(g, us, optics, &ctx, &[optics])
        };
        assert_eq!(worth(&g), 0, "nothing overseas");
        // The east unknown.
        let east: Vec<PlotIdx> = plots.iter().copied().filter(|&q| g.map.xy(q).0 >= 12).collect();
        for &q in &east {
            g.plot_set_revealed(q, ours, false, false, None, false);
        }
        assert_eq!(worth(&g), 1700, "an unknown map");
        for &q in &east {
            g.plot_set_revealed(q, ours, true, false, None, false);
        }
        assert_eq!(worth(&g), 0);
        // A site there.
        crate::testkit::cities_only_where(&mut g, |x, _| x >= 12);
        assert_eq!(worth(&g), 1700, "a city site");
        crate::testkit::cities_only_where(&mut g, |_, _| false);
        assert_eq!(worth(&g), 0);
        // Another team's port, at peace.
        crate::testkit::cities_only_where(&mut g, |x, y| (x, y) == (14, 3));
        g.player_found(them, 14, 3);
        assert_eq!(g.players[them].cities.len(), 1);
        crate::testkit::cities_only_where(&mut g, |_, _| false);
        assert!(!g.at_war(ours, theirs));
        assert_eq!(worth(&g), 1700, "a foreign city");
        g.teams[theirs].vassal[ours] = true;
        assert_eq!(worth(&g), 0, "our vassal's");
    }

    /// Farms, granaries and health are worth nothing to a player that ignores food.
    #[test]
    fn a_player_that_ignores_food_does_not_research_for_it() {
        let p = PlayerId(0);
        let mut g = crate::testkit::one_landmass_game_with(43, &["CIVILIZATION_BANNOR", "CIVILIZATION_ELOHIM"]);
        g.player_init_city(p, 6, 5, true, true);
        let q = g.map.plot_xy(7, 5).unwrap();
        g.plot_set_bonus_type(q, Some(g.d.t("BONUS_CORN")));
        let t = g.d.t::<TechType>("TECH_AGRICULTURE");
        let land = |g: &Game| builds_value(g, p, t, &make_ctx(g, p));
        let buildings = |g: &Game| unlocks::buildings(g, p, t, &[t], false);
        let sick = g.d.techs.keys().find(|&t| g.d.techs[t].health > 0).expect("a tech with health");
        let before = (land(&g), buildings(&g), tech_value_static(&g, p, sick));
        assert!(before.0 > 0, "a farm on corn");
        g.players[p].ignore_food = true;
        assert_eq!(land(&g), 0, "it builds no farm");
        assert!(buildings(&g) < before.1, "a Granary keeps no food");
        assert_eq!(tech_value_static(&g, p, sick), before.2 - 50 * g.d.techs[sick].health);
    }

    #[test]
    fn a_tower_needs_its_mana_and_only_pays_once() {
        let mut g = two_cities();
        let p = PlayerId(0);
        let t = g.d.t("TECH_ELEMENTALISM");
        let b = g.d.t::<BuildingType>("BUILDING_TOWER_OF_THE_ELEMENTS");
        let class = g.d.buildings[b].building_class_type.unwrap();
        let c = g.players[p].cities[0];
        let q = g.map.plot_ids().find(|&q| !g.plot_is_water(q) && !g.plot_is_impassable(q) && g.map.plots[q].owner.is_none()).unwrap();
        let (x, y) = g.map.xy(q);
        g.player_init_city(p, x, y, true, true);
        let other = g.players[p].cities[1];
        let value = |g: &Game| unlocks::buildings(g, p, t, &[t], true);
        assert!(!g.city_can_construct_after_research(c, b, &[t]));
        let mut best = 0;
        for site in [c, other] {
            for name in ["BONUS_MANA_FIRE", "BONUS_MANA_WATER"] {
                g.city_change_num_bonuses(site, g.d.t(name), 1);
            }
            assert!(g.city_can_construct_after_research(site, b, &[t]));
            assert!(!g.city_can_construct(site, b, false, false, false));
            best = best.max(crate::production::building_value(&g, site, b, 0));
        }
        assert!(best > 0);
        let both = value(&g);
        g.players[p].building_class_making[class] = 1;
        assert_eq!(both - value(&g), (best + values(g.d).building_value[b].max(0)) / 4);
        assert!(!g.team_is_has_tech(g.players[p].team, Some(t)));
    }

    /// The Infernal Grimoire, a world wonder: its free technology is worth the research it saves,
    /// and the Infernal Pact is credited with it at the odds of winning the race, lower for each
    /// civilization that knows the Pact already.
    #[test]
    fn a_world_wonder_counts_its_free_technology_at_the_odds_of_its_race() {
        let mut g = two_cities();
        let (p, rival) = (PlayerId(0), PlayerId(1));
        let c = g.players[p].cities[0];
        let t = g.d.t::<TechType>("TECH_INFERNAL_PACT");
        let grimoire = g.d.t::<BuildingType>("BUILDING_INFERNAL_GRIMOIRE");
        assert!(crate::production::is_world_wonder(g.d, grimoire));
        let free = crate::valuation::free_tech_points(&g, p);
        let worth = crate::production::building_value(&g, c, grimoire, 0);
        assert!(free > 0 && worth > 0);
        let credit = |g: &Game| unlocks::building(g, p, grimoire, Preview { techs: &[t], ..Default::default() }, true);
        assert_eq!(credit(&g), worth * 30 / 100 / 4);
        g.team_set_has_tech(g.players[rival].team, t, true, Some(rival), false, false);
        assert_eq!(credit(&g), worth * 15 / 100 / 4, "the second to know it");
    }

    /// The First Hearth's race is likelier won with its Wheat and Cow than without them.
    #[test]
    fn a_world_wonder_counts_the_resources_that_speed_it_up() {
        let mut g = two_cities();
        let p = PlayerId(0);
        let c = g.players[p].cities[0];
        let d = g.d;
        let hearth = d.t::<BuildingType>("BUILDING_FIRST_HEARTH");
        let t = d.t::<TechType>("TECH_AGRICULTURE");
        let (wheat, cow) = (d.t::<BonusType>("BONUS_WHEAT"), d.t::<BonusType>("BONUS_COW"));
        for q in g.map.plot_ids() {
            g.map.plots[q].bonus_type = None;
        }
        for c in g.players[p].cities.clone() {
            g.cities[c].num_bonuses[wheat] = 0;
            g.cities[c].num_bonuses[cow] = 0;
        }
        let odds = |g: &Game| unlocks::wonder_odds(g, p, hearth);
        g.teams[g.players[p].team].has_tech[t] = false;
        let first = odds(&g);
        let plot = g.map.plot_ids().find(|&q| g.map.plots[q].owner == Some(p)).unwrap();
        g.map.plots[plot].bonus_type = Some(wheat);
        let near = odds(&g);
        g.cities[c].num_bonuses[wheat] = 1;
        let one = odds(&g);
        g.cities[c].num_bonuses[cow] = 1;
        let both = odds(&g);
        assert!(first < near && near < one && one < both, "{first} {near} {one} {both}");
    }

    #[test]
    fn knights_require_horses_and_get_more_credit_with_a_stable() {
        let mut g = two_cities();
        let p = PlayerId(0);
        let c = g.players[p].cities[0];
        let t = g.d.t("TECH_WARHORSES");
        let riding = g.d.t("TECH_HORSEBACK_RIDING");
        let stable = g.d.t("BUILDING_STABLE");
        let knight = g.d.t("UNIT_KNIGHT");
        let value = |g: &Game| unlocks::specialists(g, p, &make_ctx(g, p), t, &[riding, t], false);
        assert_eq!(value(&g), 0);
        g.city_change_num_bonuses(c, g.d.t("BONUS_HORSE"), 1);
        assert!(!can_field(&g, p, knight, &[t]));
        let later = value(&g);
        assert!(later > 0);
        g.city_set_num_real_building(c, stable, 1);
        assert!(value(&g) > later);
        assert!(!g.city_can_train(c, knight, false, false, false, false));
        let plan = |g: &Game| unlocks::specialists(g, p, &make_ctx(g, p), t, &[t], true);
        assert_eq!(plan(&g), 0, "no one can upgrade yet");
        g.player_init_unit(p, g.d.t("UNIT_HORSE_ARCHER"), g.cities[c].x, g.cities[c].y, Some(UnitAIType::UNITAI_ATTACK), None);
        assert!(plan(&g) > 0);
        g.city_change_num_bonuses(c, g.d.t("BONUS_HORSE"), -1);
        assert_eq!(plan(&g), 0, "losing a resource removes the goal");
    }

    /// The rules refuse an AI player's missionary any upgrade below level 2, so a fresh one is no
    /// ready upgrade to the priest a tech opens.
    #[test]
    fn a_fresh_missionary_is_no_upgrade_to_a_priest() {
        let mut g = two_cities();
        let d = g.d;
        let p = PlayerId(0);
        let c = g.players[p].cities[0];
        let kilmorph = d.t::<ReligionType>("RELIGION_RUNES_OF_KILMORPH");
        let priesthood = d.t::<TechType>("TECH_PRIESTHOOD");
        g.city_set_has_religion(c, kilmorph, true, false, false);
        g.player_set_last_state_religion(p, Some(kilmorph));
        assert_eq!(g.player_get_state_religion(p), Some(kilmorph));
        g.city_set_num_real_building(c, d.t::<BuildingType>("BUILDING_TEMPLE_OF_KILMORPH"), 1);
        let (x, y) = (g.cities[c].x, g.cities[c].y);
        let thane = g.player_init_unit(p, d.t::<UnitType>("UNIT_DISCIPLE_RUNES_OF_KILMORPH"), x, y, Some(UnitAIType::UNITAI_MISSIONARY), None);
        assert_eq!(g.units[thane].level, 1);
        let value = |g: &Game| unlocks::specialists(g, p, &make_ctx(g, p), priesthood, &[priesthood], false);
        let fresh = value(&g);
        assert!(fresh > 0, "a priest to train");
        g.units[thane].level = 2;
        assert!(value(&g) > fresh, "a missionary of level 2 may become the priest");
    }

    #[test]
    fn yield_gains_count_the_mines_we_work() {
        let g = two_cities();
        let p = PlayerId(0);
        let mut ctx = make_ctx(&g, p);
        let t = g.d.t("TECH_BLASTING_POWDER");
        let before = builds_value(&g, p, t, &ctx);
        ctx.worked.push(g.d.t("IMPROVEMENT_FARM"));
        assert_eq!(builds_value(&g, p, t, &ctx), before);
        let mine = g.d.t::<ImprovementType>("IMPROVEMENT_MINE");
        ctx.worked.extend([mine, mine]);
        assert_eq!(builds_value(&g, p, t, &ctx) - before, 2 * 15 * LAND_WEIGHT);
    }

    #[test]
    fn new_metal_only_benefits_soldiers_who_could_improve() {
        let mut g = two_cities();
        let p = PlayerId(0);
        let c = g.players[p].cities[0];
        let t = g.d.t("TECH_MITHRIL_WORKING");
        let value = |g: &Game| unlocks::weapons(g, p, &make_ctx(g, p), t);
        let before = value(&g);
        let u = g.player_init_unit(p, g.d.t("UNIT_CHAMPION"), g.cities[c].x, g.cities[c].y, Some(UnitAIType::UNITAI_ATTACK), None);
        let bare = value(&g);
        assert!(bare > before);
        g.unit_set_has_promotion(u, g.d.t("PROMOTION_IRON_WEAPONS"), true);
        assert!(before < value(&g) && value(&g) < bare);
        g.unit_set_has_promotion(u, g.d.t("PROMOTION_MITHRIL_WEAPONS"), true);
        assert_eq!(value(&g), before);
    }

    #[test]
    fn a_strong_city_defender_does_not_hide_an_attack_upgrade() {
        let mut g = two_cities();
        let p = PlayerId(0);
        let c = g.players[p].cities[0];
        let t = g.d.t("TECH_RAGE");
        g.city_set_num_real_building(c, g.d.t("BUILDING_TRAINING_YARD"), 1);
        g.player_init_unit(p, g.d.t("UNIT_CHAMPION"), g.cities[c].x, g.cities[c].y, Some(UnitAIType::UNITAI_ATTACK), None);
        let mut ctx = make_ctx(&g, p);
        ctx.best_defense = 2000;
        ctx.best_attack = 600;
        let benefit = |g: &Game| unlocks::specialists(g, p, &ctx, t, &[t], true);
        let one = benefit(&g);
        assert!(one > 0);
        let limit = g.d.unit_classes[g.d.t::<UnitClassType>("UNITCLASS_BERSERKER")].max_player_instances;
        for count in 2..=limit + 1 {
            g.player_init_unit(p, g.d.t("UNIT_CHAMPION"), g.cities[c].x, g.cities[c].y, Some(UnitAIType::UNITAI_ATTACK), None);
            assert_eq!(benefit(&g), one * count.min(limit));
        }
        ctx.best_attack = 2000;
        assert_eq!(unlocks::specialists(&g, p, &ctx, t, &[t], true), 0);
    }

    #[test]
    fn archmage_requires_an_eligible_veteran() {
        let mut g = two_cities();
        let p = PlayerId(0);
        let c = g.players[p].cities[0];
        let t = g.d.t("TECH_STRENGTH_OF_WILL");
        let value = |g: &Game| unlocks::specialists(g, p, &make_ctx(g, p), t, &[t], true);
        g.city_change_num_bonuses(c, g.d.t("BONUS_REAGENTS"), 1);
        let u = g.player_init_unit(p, g.d.t("UNIT_MAGE"), g.cities[c].x, g.cities[c].y, Some(UnitAIType::UNITAI_MAGE), None);
        g.units[u].level = 5;
        assert_eq!(value(&g), 0);
        g.units[u].level = 6;
        assert!(value(&g) > 0);
    }

    /// The defense goal's bar parts the archers from the units they replace.
    #[test]
    fn the_defense_bar_parts_archers_from_warriors() {
        let d = ffh_data::global();
        let defense = |name: &str| unit_defense(d, &d.units[d.t::<UnitType>(name)]);
        for name in ["UNIT_ARCHER", "UNIT_DWARVEN_SLINGER", "UNIT_LONGBOWMAN"] {
            assert!(defense(name) >= DEFENSE_MIN, "{name}: {}", defense(name));
        }
        for name in ["UNIT_WARRIOR", "UNIT_AXEMAN", "UNIT_JAVELIN_THROWER"] {
            assert!(defense(name) < DEFENSE_MIN, "{name}: {}", defense(name));
        }
    }

    #[test]
    fn defense_goal_under_pressure_without_archers() {
        let mut g = two_cities();
        let d = g.d;
        let archery = d.t::<TechType>("TECH_ARCHERY");
        // A civ whose archer is an archer-level city defender and who has none yet.
        let p = g
            .player_ids()
            .filter(|&p| g.players[p].alive && !g.player_is_barbarian(p))
            .find(|&p| {
                let ctx = make_ctx(&g, p);
                ctx.best_defense < DEFENSE_MIN && best_military(&g, p, &[archery]).0 >= DEFENSE_MIN
            })
            .expect("a civ without archers whose archers defend cities");
        let team = g.players[p].team;
        for name in ["TECH_HUNTING", "TECH_MINING"] {
            let t = d.t::<TechType>(name);
            if !g.team_is_has_tech(team, Some(t)) {
                g.team_set_has_tech(team, t, true, Some(p), false, false);
            }
        }
        assert!(g.player_can_research(p, archery));
        let mut ctx = make_ctx(&g, p);
        ctx.pressure = DEFENSE_PRESSURE - 1;
        assert_eq!(defense_goal(&g, p, &ctx), None, "no defense goal at low pressure");
        ctx.pressure = DEFENSE_PRESSURE;
        assert_eq!(defense_goal(&g, p, &ctx), Some(archery));
        // Archers known: no defense goal.
        g.team_set_has_tech(team, archery, true, Some(p), false, false);
        let mut ctx = make_ctx(&g, p);
        ctx.pressure = 6;
        assert!(ctx.best_defense >= DEFENSE_MIN);
        assert_eq!(defense_goal(&g, p, &ctx), None);
    }

    /// A Tolerant leader plans for the units its captured cities train as their founder's
    /// civilization does, the facility for them included, but not for its heroes.
    #[test]
    fn a_captured_citys_units_count_for_a_tolerant_leader() {
        let (mut g, _, captured) = crate::testkit::tolerant_game(31, "CIVILIZATION_CALABIM");
        let p = PlayerId(0);
        let d = g.d;
        let techs = [d.t::<TechType>("TECH_BRONZE_WORKING"), d.t::<TechType>("TECH_CODE_OF_LAWS")];
        let unit = |name: &str| d.t::<UnitType>(name);
        for name in ["UNIT_AXEMAN", "UNIT_MOROI", "UNIT_VAMPIRE"] {
            assert!(unit_available(&g, p, unit(name), &techs), "{name}");
        }
        g.cities[captured].civ = g.player_get_civilization_type(p);
        assert!(unit_available(&g, p, unit("UNIT_AXEMAN"), &techs));
        for name in ["UNIT_MOROI", "UNIT_VAMPIRE"] {
            assert!(!unit_available(&g, p, unit(name), &techs), "{name} without the Calabim's city");
        }
    }

    /// A captured city's siege engine counts as ours: the elves have no Catapult, a Khazad city of
    /// a Tolerant leader has the Trebuchet.
    #[test]
    fn a_captured_citys_siege_engine_is_ours() {
        let (mut g, home, captured) = crate::testkit::tolerant_game(32, "CIVILIZATION_KHAZAD");
        let p = PlayerId(0);
        let d = g.d;
        g.setup.players[p.idx()].civ = Some(d.t::<CivilizationType>("CIVILIZATION_LJOSALFAR"));
        // (The capital is the elves' too: it keeps the civilization it was founded by.)
        g.cities[home].civ = g.player_get_civilization_type(p);
        assert!(!has_siege(&g, p));
        let team = g.players[p].team;
        g.team_set_has_tech(team, d.t::<TechType>("TECH_CONSTRUCTION"), true, Some(p), false, false);
        assert!(has_siege(&g, p), "the Trebuchet");
        g.cities[captured].civ = g.player_get_civilization_type(p);
        assert!(!has_siege(&g, p));
    }

    /// The siege goal is the engine the least research away, the Catapult: not the Berserker, no
    /// siege engine, nor the Cannon, before it in the data.
    #[test]
    fn the_siege_goal_is_the_nearest_engine() {
        let d = ffh_data::global();
        let construction = d.t::<TechType>("TECH_CONSTRUCTION");
        let mut g = crate::testkit::one_landmass_game_with(36, &["CIVILIZATION_BANNOR", "CIVILIZATION_INFERNAL"]);
        for (p, x) in [(PlayerId(0), 4), (PlayerId(1), 12)] {
            g.player_init_city(p, x, 5, true, true);
            let team = g.players[p].team;
            for (name, known) in [("TECH_CRAFTING", true), ("TECH_MASONRY", true), ("TECH_CONSTRUCTION", false), ("TECH_BLASTING_POWDER", false)] {
                g.team_set_has_tech(team, d.t::<TechType>(name), known, Some(p), false, false);
            }
            assert_eq!(siege_step_tech(&g, p), Some(construction), "{p:?}");
            g.team_set_has_tech(team, construction, true, Some(p), false, false);
            assert_eq!(siege_step_tech(&g, p), None, "{p:?}");
        }
        assert!(!is_siege_unit(&d.units[d.t::<UnitType>("UNIT_BERSERKER")]) && is_siege_unit(&d.units[d.t::<UnitType>("UNIT_CATAPULT")]));
    }

    /// The defense goal is researched next whatever else pulls: here a spike's Catapult and the siege
    /// goal on one tech.
    #[test]
    fn the_defense_goal_comes_before_every_other_goal() {
        use ffh_core::player::grand_plan::Step;
        let mut g = crate::testkit::one_landmass_game_with(36, &["CIVILIZATION_BANNOR", "CIVILIZATION_ELOHIM"]);
        let d = g.d;
        let (p, foe) = (PlayerId(0), PlayerId(1));
        g.player_init_city(p, 4, 5, true, true);
        g.player_init_city(foe, 12, 5, true, true);
        let (team, theirs) = (g.players[p].team, g.players[foe].team);
        for name in ["TECH_CRAFTING", "TECH_MASONRY", "TECH_MINING", "TECH_HUNTING", "TECH_ANCIENT_CHANTS"] {
            g.team_set_has_tech(team, d.t::<TechType>(name), true, Some(p), false, false);
        }
        let warrior = d.t::<UnitType>("UNIT_WARRIOR");
        for _ in 0..80 {
            g.player_init_unit(p, warrior, 4, 5, Some(UnitAIType::UNITAI_ATTACK), None);
        }
        for _ in 0..3 {
            g.player_init_unit(foe, warrior, 12, 5, Some(UnitAIType::UNITAI_CITY_DEFENSE), None);
        }
        g.team_meet(team, theirs, false);
        g.team_declare_war(team, theirs, false, None);
        g.setup.game_turn = 70;
        g.elapsed_game_turns = 70;
        g.plot_set_revealed(g.map.plot_xy(12, 5).unwrap(), team, true, false, None, false);
        let plan = &mut g.players[p].grand_plan;
        (plan.step, plan.target, plan.unit, plan.goal, plan.since, plan.until) = (Step::Spike, Some(theirs), Some(d.t("UNIT_CATAPULT")), 2, 69, 200);
        let (archery, construction) = (d.t::<TechType>("TECH_ARCHERY"), d.t::<TechType>("TECH_CONSTRUCTION"));
        // (A beaker short of it, and Archery far off: what a tech is worth is divided by its turns.)
        g.team_set_research_progress(team, archery, -5000, p);
        g.team_set_research_progress(team, construction, g.team_get_research_cost(team, construction) - 1, p);
        let ctx = make_ctx(&g, p);
        assert!(ctx.siege_want);
        assert!(crate::grand_plan::techs(&g, p).contains(&construction));
        let pull = |t: TechType| goal_bonus(&g, p, &ctx, false).iter().filter(|b| b.0 == t).map(|b| b.1).sum::<i64>();
        assert!(pull(construction) > pull(archery));
        assert_eq!(defense_goal(&g, p, &ctx), Some(archery));
        assert_eq!(choose(&g, p), Some(archery));
    }

    /// Hidden wild units near a city are no pressure on research; those in the open are.
    #[test]
    fn hidden_wild_units_are_no_pressure() {
        let mut g = crate::testkit::one_landmass_game(36);
        let (d, p) = (g.d, PlayerId(0));
        g.player_init_city(p, 4, 5, true, true);
        g.setup.game_turn = 70;
        let wild = g.wild_players()[0];
        let alone = field_ctx(&g, p).pressure;
        for (name, more) in [("UNIT_MISTFORM", 0), ("UNIT_WARRIOR", 2)] {
            for _ in 0..4 {
                g.player_init_unit(wild, d.t::<UnitType>(name), 7, 5, Some(UnitAIType::UNITAI_ATTACK), None);
            }
            assert_eq!(field_ctx(&g, p).pressure - alone, more, "{name}");
        }
    }

    /// What a religion is worth does not move with the tech being researched now, an Inspired one (twice
    /// the rate) or another.
    #[test]
    fn a_faith_is_worth_the_same_whatever_is_researched() {
        let mut g = cities_of([("CIVILIZATION_SHEAIM", "LEADER_OS-GABELLA"), ("CIVILIZATION_ELOHIM", "LEADER_EINION")]);
        let (d, p) = (g.d, PlayerId(0));
        let veil = d.t::<ReligionType>("RELIGION_THE_ASHEN_VEIL");
        let c = g.players[p].cities[0];
        g.city_set_has_religion(c, veil, true, false, false);
        g.city_change_free_specialist_count(c, d.t::<SpecialistType>("SPECIALIST_GREAT_SCIENTIST"), 10);
        let open: Vec<TechType> = d.techs.keys().filter(|&t| g.player_can_research(p, t) && g.player_tech_research_bonus_percent(p, t) == 0).collect();
        let (ordinary, inspired) = (open[0], open[1]);
        g.players[p].inspired = vec![inspired];
        assert!(g.player_tech_research_bonus_percent(p, inspired) >= 50);
        g.player_clear_research_queue(p);
        let (rate, worth) = (crate::tech_plan::base_rate(&g, p), faith_value(&g, p, veil));
        assert!(worth > 0);
        for t in [ordinary, inspired] {
            g.player_clear_research_queue(p);
            g.player_push_research(p, t, true);
            assert_eq!(g.player_get_current_research(p), Some(t));
            assert!((crate::tech_plan::base_rate(&g, p) - rate).abs() <= 1, "{}", d.techs[t].base.type_);
            assert!((faith_value(&g, p, veil) - worth).abs() * 20 <= worth, "{}", d.techs[t].base.type_);
        }
        assert!(g.player_calculate_research_rate(p, None) > rate * 3 / 2, "the rules' rate is doubled");
    }
}
