//! Extension points (docs/AI_ARCHITECTURE.md, section 8; principles R2 and R5): where content --
//! the civilizations (`civs/`), the leader traits (`traits.rs`), the great-person cards (`cards.rs`
//! and the `cards_*` batches), the world spells and rituals (`world_spells.rs`, `world_rituals.rs`,
//! `lanun_khazad.rs`, `sea_ice.rs`) -- and the probes (`probes.rs`) enter the generic AI. Each
//! point is a list below, read in one place (the function after it); the generic modules call
//! only these readers, never a content or probe module. A new system adds its entries here, not
//! conditionals in the central modules, and keeps its names (units, techs, civilizations, traits)
//! inside its own module.
//!
//! Five kinds of point:
//! - **Job generators** (Layer 3a): content's own objectives, acted on at fixed phases of
//!   `Ai::play_turn` ([`start_turn`], [`empire_turn`], [`content_turn`], [`end_turn`]): a world
//!   spell's target, a ritual's city, the Khazad's tunnels. Until Layer 3a's allocator exists they
//!   choose and act in one step.
//! - **Demand generators** (Layer 3b): what content asks of a city's production ([`city_demand`],
//!   [`army_demand`]) and of research ([`tech_goals`], [`arcane_path`], [`summon_spheres`],
//!   [`research_needs`]), and the cities a demand holds ([`city_locked`]).
//! - **Decision overrides**: a function at a named decision (the garrison quota, settlers allowed,
//!   research, war and peace, raid wars, razing, the civic review) that returns an [`Override`]: the
//!   value put in place of the standard one and its reason, recorded in telemetry (the decision
//!   `override`: the point's name as the choice, the reason as the rule; [`fired`]). The probes
//!   are overrides at the points they use; the first override a list gives is taken.
//! - **Executors** (Layer 4): how a content unit, group or spell acts once it is its own
//!   ([`group`], [`sea_worker`], [`field_job`], [`before_army`], [`after_army`], [`great_person`],
//!   [`keeps_job`], [`may_cast`], [`own_spell`], [`own_unit`]).
//! - **Value terms** (Layer 2): what content adds to a generic value where the rules' own
//!   estimates cannot see it (buildings, civics, techs, promotions, spells, sites, mana, trade,
//!   improvements, processes, the gold kept and saved, settlers, the war bar, summons).
//!
//! The order within each list is the order the calls had before the registry, so the games are
//! the same (2026-12-07; docs/AI_LOG.md, "Extension points for content and probes").

use ffh_core::game::Game;
use ffh_core::ids::*;
use ffh_data::*;

use crate::production::Choice;
use crate::view::View;
use crate::Ai;

// ---------------------------------------------------------------------------------------------
// Decision overrides: the answer type and its telemetry
// ---------------------------------------------------------------------------------------------

/// A decision override's answer: the value put in place of the standard decision's, and why.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct Override<T> {
    pub value: T,
    pub why: &'static str,
}

impl<T> Override<T> {
    pub const fn new(value: T, why: &'static str) -> Override<T> {
        Override { value, why }
    }
}

/// An override of player `p`'s decision at `point` taken: recorded in telemetry (decision
/// `override`, the point as the choice, the reason as the rule, `value` as its value).
fn fired<T>(g: &Game, p: PlayerId, point: &'static str, o: Override<T>, value: i64) -> T {
    g.tel_decision(p, "override", point, o.why, value, String::new);
    o.value
}

// ---------------------------------------------------------------------------------------------
// Job generators: content's turn
// ---------------------------------------------------------------------------------------------

/// A content turn: its objectives chosen and acted on, at one phase of `Ai::play_turn`.
pub type Turn = fn(&Ai, &mut Game, &mut View);

/// Every player (the barbarians too), on the first call of its turn, before the view is built
/// and any unit moves.
const START_TURN: &[fn(&mut Game, PlayerId)] = &[
    crate::lanun_khazad::delve_travel, // units take the Khazad's tunnels before they play
];

/// [`START_TURN`]'s entries for player `p`.
pub fn start_turn(g: &mut Game, p: PlayerId) {
    for f in START_TURN {
        f(g, p);
    }
}

/// A civilization's turn, after the empire decisions and diplomacy, before the governors and the
/// armies' preparation.
const EMPIRE_TURN: &[Turn] = &[
    crate::civs::turn, // civ-mechanics
    |_, g, v| crate::traits::turn(g, v), // trait-play
    |_, g, v| crate::draft::turn(g, v), // after the Bannor's Donal recruits: a draft leaves him fewer citizens
];

/// [`EMPIRE_TURN`]'s entries for the view's player.
pub fn empire_turn(ai: &Ai, g: &mut Game, v: &mut View) {
    for f in EMPIRE_TURN {
        f(ai, g, v);
    }
}

/// The cards' and the world rituals' turn, after the governors and the armies' preparation,
/// before any unit moves (docs/CARDS.md): each card batch, then the civilization's world ritual,
/// then the Lanun's storm and the Khazad's tunnels. Content the generic AI already handles (units
/// and buildings it values by their stats) needs nothing here.
const CONTENT_TURN: &[Turn] = &[
    |_, g, v| crate::cards_map_rules::turn(g, v), // batch B9: the map and movement cards
    |_, g, v| crate::cards_world_spells::turn(g, v), // batch B3: the card world spells
    |_, g, v| crate::cards_deck_ui::turn(g, v), // batch B0: the deck UI's three targeted cards
    |_, g, v| crate::cards_battle_magic::turn(g, v), // batch B1: the battle magic cards
    |_, g, v| crate::cards_new_civs::turn(g, v), // batch B4: the new civilizations
    |_, g, v| crate::cards_economy::turn(g, v), // batch B10: the economy cards
    |_, g, v| crate::cards_world_spells_2::turn(g, v), // batch B7: the second card world spells and the rituals
    |_, g, v| crate::cards_new_civs_2::turn(g, v), // batch B8: the new civilizations, second batch
    |_, g, v| crate::cards_battle_more::turn(g, v), // batch B6: the battle cards, second batch
    |ai, g, v| crate::world_rituals::turn(ai, g, v), // the civilization's world ritual
    |_, g, v| crate::items::turn(g, v.p), // items and chests on the ground
    |_, g, v| crate::esus::turn(g, v), // the Council of Esus' agents
    |_, g, v| crate::lanun_khazad::turn(g, v), // the Lanun's storm, the Khazad's tunnels
    |_, g, v| crate::wild_gates::turn(g, v), // the Sheaim's Worldbreak
];

/// [`CONTENT_TURN`]'s entries for the view's player.
pub fn content_turn(ai: &Ai, g: &mut Game, v: &mut View) {
    for f in CONTENT_TURN {
        f(ai, g, v);
    }
}

/// Once the player's units have moved (a unit's own action that must not hold its stack back),
/// and whether the barbarians play it too.
const END_TURN: &[(fn(&mut Game, PlayerId), bool)] = &[
    (crate::cards_battle_arms::end_turn, false),
    (crate::sea_ice::end_turn, true), // Break ice near our cities
    (crate::casting::sironas_touch, false), // the Shrine of Sirona's free heal
    (crate::casting::seven_pines_peace, false), // the Seven Pines' free peace
    (crate::casting::corlindales_peace, false), // Corlindale's, at the price of his life
];

/// [`END_TURN`]'s entries for player `p` (`barbarian`: the barbarians' own entries only).
pub fn end_turn(g: &mut Game, p: PlayerId, barbarian: bool) {
    for &(f, barbarians_too) in END_TURN {
        if !barbarian || barbarians_too {
            f(g, p);
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Demand generators: production and research
// ---------------------------------------------------------------------------------------------

/// What a demand generator is asked about: a city choosing its production.
pub struct CityAsk {
    pub c: CityId,
    pub threat: i32,
    pub at_war: bool,
}

/// A production choice a content module asks of a city, if any.
pub type Demand = fn(&Ai, &Game, &CityAsk) -> Option<Choice>;

/// A directly ruled city's content items, right after the settler step of `production::decide`,
/// each with the reason production records.
const CITY_DEMAND: &[(Demand, &str)] = &[
    (|ai, g, a| crate::civs::production(ai, g, a.c, a.threat), "civ_mechanics"),
    (|_, g, a| crate::grand_plan::contract(g, a.c), "contract"),
    (|_, g, a| crate::traits::production(g, a.c, a.threat), "trait_play"),
    (|_, g, a| crate::cards_economy::production(g, a.c, a.threat, a.at_war), "card_economy"),
];

/// The first of [`CITY_DEMAND`]'s choices for the city that `ok` accepts, and its reason.
pub fn city_demand(ai: &Ai, g: &Game, a: &CityAsk, ok: impl Fn(&Choice) -> bool) -> Option<(Choice, &'static str)> {
    CITY_DEMAND.iter().find_map(|&(f, why)| f(ai, g, a).filter(|ch| ok(ch)).map(|ch| (ch, why)))
}

/// The great-person cards' units, in `production::decide`'s army step while the army is
/// affordable.
const ARMY_DEMAND: &[(Demand, &str)] = &[(|_, g, a| crate::cards_map_rules::production(g, a.c, a.threat), "card_unit")];

/// The first of [`ARMY_DEMAND`]'s choices for the city that `ok` accepts, and its reason.
pub fn army_demand(ai: &Ai, g: &Game, a: &CityAsk, ok: impl Fn(&Choice) -> bool) -> Option<(Choice, &'static str)> {
    ARMY_DEMAND.iter().find_map(|&(f, why)| f(ai, g, a).filter(|ch| ok(ch)).map(|ch| (ch, why)))
}

/// A fortification a city's defence asks of its production (docs/AI_ARCHITECTURE.md, 7.2): given
/// the soldier the asking step would train instead (`None`: asked alone), a building whose forecast
/// beats it.
pub type DefenceDemand = fn(&Game, CityId, Option<UnitType>) -> Option<crate::fortify::Fortify>;

/// The defence's demands: the `FortifyBuilding` demand (`fortify::demand`, the guards' next
/// upgrade on Layer 1's `lost_with_building`). Asked by `production::decide` and
/// `governor::decide` at their garrison steps (with the soldier) and after them (alone).
const DEFENCE_DEMAND: &[DefenceDemand] = &[crate::fortify::demand];

/// The first of [`DEFENCE_DEMAND`]'s answers for city `c`, `soldier` the defender the asking step
/// would train instead.
pub fn defence_demand(g: &Game, c: CityId, soldier: Option<UnitType>) -> Option<crate::fortify::Fortify> {
    DEFENCE_DEMAND.iter().find_map(|f| f(g, c, soldier))
}

/// A city whose queue a demand holds (nothing goes in front of it, nothing is taken off it): a
/// world ritual under way (`world_rituals::locked`).
const CITY_LOCKED: &[fn(&Game, CityId) -> bool] = &[crate::world_rituals::locked];

/// Does a demand of [`CITY_LOCKED`] hold city `c`'s queue?
pub fn city_locked(g: &Game, c: CityId) -> bool {
    CITY_LOCKED.iter().any(|f| f(g, c))
}

pub use crate::civs::TechGoals;

/// A research plan's own goals (`tech_plan::goals`, from FfH's `AI_chooseTech`): the
/// civilization's beelines, early military tech and lore religion.
const TECH_GOALS: &[fn(&Game, PlayerId) -> TechGoals] = &[crate::civs::tech_goals];

/// Techs a research plan heads for after its beelines (`tech_plan::Step::Own`), most urgent first.
const OWN_TECHS: &[fn(&Game, PlayerId) -> Option<TechType>] = &[crate::civs::own_tech];

/// [`OWN_TECHS`] for player `p`, in list order.
pub fn own_techs(g: &Game, p: PlayerId) -> Vec<TechType> {
    OWN_TECHS.iter().filter_map(|f| f(g, p)).collect()
}

/// [`TECH_GOALS`] for player `p`, merged: the first early military tech and religion given, every
/// beeline in list order.
pub fn tech_goals(g: &Game, p: PlayerId) -> TechGoals {
    let mut out = TechGoals::default();
    for f in TECH_GOALS {
        let t = f(g, p);
        out.early_military = out.early_military.or(t.early_military);
        out.religion = out.religion.or(t.religion);
        out.beelines.extend(t.beelines);
    }
    out
}

/// Players who head for Sorcery once the economy's tier 2 is in, by a sphere tech
/// (`tech_plan`'s arcane step): the magic leaders.
const ARCANE_PATH: &[fn(&Game, PlayerId) -> bool] = &[crate::traits::arcane_path];

/// Does player `p` take [`ARCANE_PATH`]?
pub fn arcane_path(g: &Game, p: PlayerId) -> bool {
    ARCANE_PATH.iter().any(|f| f(g, p))
}

/// Players whose sphere tech on the arcane path prefers the summoning sphere among equals.
const SUMMON_SPHERES: &[fn(&Game, PlayerId) -> bool] = &[crate::traits::summon_spheres];

/// Does player `p` prefer the summoning sphere ([`SUMMON_SPHERES`])?
pub fn summon_spheres(g: &Game, p: PlayerId) -> bool {
    SUMMON_SPHERES.iter().any(|f| f(g, p))
}

/// Techs content needs researched, pulled toward by `research::goal_bonus`.
const RESEARCH_NEEDS: &[fn(&Game, PlayerId) -> Vec<TechType>] = &[];

/// [`RESEARCH_NEEDS`] for player `p`, in list order.
pub fn research_needs(g: &Game, p: PlayerId) -> Vec<TechType> {
    let mut out = Vec::new();
    for f in RESEARCH_NEEDS {
        out.extend(f(g, p));
    }
    out
}

// ---------------------------------------------------------------------------------------------
// Decision overrides
// ---------------------------------------------------------------------------------------------

/// A city's garrison quota, given the standard one (`production == true`: the quota production
/// trains to, in `production::decide` and `governor::garrison_need`; false: the placement's,
/// `units::garrison_quota`).
const GARRISON_QUOTA: &[fn(&Game, PlayerId, i32, bool) -> Option<Override<i32>>] = &[crate::probes::garrison_need];

/// Player `p`'s garrison quota for a city ([`GARRISON_QUOTA`]), given the standard one.
pub fn garrison_quota(g: &Game, p: PlayerId, standard: i32, production: bool) -> i32 {
    match GARRISON_QUOTA.iter().find_map(|f| f(g, p, standard, production)) {
        Some(o) => fired(g, p, "garrison_quota", o, o.value as i64),
        None => standard,
    }
}

/// Whether a city keeps its whole garrison when its owner is broke or cannot afford one more
/// unit (the standard cuts it to one a city).
const KEEPS_GARRISON: &[fn(&Game, PlayerId) -> Option<Override<bool>>] = &[crate::probes::keeps_garrison];

/// Does player `p` keep its whole garrison ([`KEEPS_GARRISON`]; standard: no)?
pub fn keeps_garrison(g: &Game, p: PlayerId) -> bool {
    match KEEPS_GARRISON.iter().find_map(|f| f(g, p)) {
        Some(o) => fired(g, p, "keeps_garrison", o, i64::from(o.value)),
        None => false,
    }
}

/// Whether the second defender (in the capital and near barbarians) is skipped.
const SKIPS_SECOND_DEFENDER: &[fn(&Game, PlayerId) -> Option<Override<bool>>] = &[crate::probes::skips_second_defender];

/// Does player `p` skip the second defender ([`SKIPS_SECOND_DEFENDER`]; standard: no)?
pub fn skips_second_defender(g: &Game, p: PlayerId) -> bool {
    match SKIPS_SECOND_DEFENDER.iter().find_map(|f| f(g, p)) {
        Some(o) => fired(g, p, "skips_second_defender", o, i64::from(o.value)),
        None => false,
    }
}

/// Whether a player trains settlers at all.
const SETTLERS_ALLOWED: &[fn(&Game, PlayerId) -> Option<Override<bool>>] = &[crate::probes::settlers_allowed];

/// May player `p` train settlers ([`SETTLERS_ALLOWED`]; standard: yes)?
pub fn settlers_allowed(g: &Game, p: PlayerId) -> bool {
    match SETTLERS_ALLOWED.iter().find_map(|f| f(g, p)) {
        Some(o) => fired(g, p, "settlers_allowed", o, i64::from(o.value)),
        None => true,
    }
}

/// Settlers at a time and the smallest city that builds one, given the standard's (`expansion::
/// settler_choice`) and the sites on the city's landmass.
const SETTLER_LIMITS: &[fn(&Game, PlayerId, (i32, i32), i32) -> Option<Override<(i32, i32)>>] = &[crate::probes::settler_limits];

/// Player `p`'s settlers at a time and the smallest city for one ([`SETTLER_LIMITS`]).
pub fn settler_limits(g: &Game, p: PlayerId, standard: (i32, i32), area_sites: i32) -> (i32, i32) {
    match SETTLER_LIMITS.iter().find_map(|f| f(g, p, standard, area_sites)) {
        Some(o) => fired(g, p, "settler_limits", o, o.value.0 as i64),
        None => standard,
    }
}

/// The lowest value of a site a player settles, given the standard's (`sites::compute`).
const SITE_MIN_VALUE: &[fn(&Game, PlayerId, i32) -> Option<Override<i32>>] = &[crate::probes::site_min_value];

/// Player `p`'s lowest site value ([`SITE_MIN_VALUE`]).
pub fn site_min_value(g: &Game, p: PlayerId, standard: i32) -> i32 {
    match SITE_MIN_VALUE.iter().find_map(|f| f(g, p, standard)) {
        Some(o) => fired(g, p, "site_min_value", o, o.value as i64),
        None => standard,
    }
}

/// How many governed cities take the AI's own production ladder as empire orders, given the
/// standard's number (`governor::empire_cities`).
const EMPIRE_CITIES: &[fn(&Game, PlayerId, usize) -> Option<Override<usize>>] = &[crate::probes::empire_cities];

/// Player `p`'s number of cities for empire orders ([`EMPIRE_CITIES`]).
pub fn empire_cities(g: &Game, p: PlayerId, standard: usize) -> usize {
    match EMPIRE_CITIES.iter().find_map(|f| f(g, p, standard)) {
        Some(o) => fired(g, p, "empire_cities", o, i64::try_from(o.value).unwrap_or(i64::MAX)),
        None => standard,
    }
}

/// Whether the field army is only the small force that clears raiders (no army target beyond it,
/// no campaign force; `production::decide`).
const SMALL_ARMY: &[fn(&Game, PlayerId) -> Option<Override<bool>>] = &[crate::probes::small_army];

/// Does player `p` keep only the small army ([`SMALL_ARMY`]; standard: no)?
pub fn small_army(g: &Game, p: PlayerId) -> bool {
    match SMALL_ARMY.iter().find_map(|f| f(g, p)) {
        Some(o) => fired(g, p, "small_army", o, i64::from(o.value)),
        None => false,
    }
}

/// A city's army and buildings, after the standard ladder's garrison, settlers, content items and
/// unit-enabling buildings (`production::decide`; `governor::decide` after its garrison).
const MILITARY_BUILD: &[fn(&Game, CityId, i32) -> Option<Override<Choice>>] = &[crate::probes::production];

/// The first of [`MILITARY_BUILD`]'s choices for city `c` that `ok` accepts, and its reason.
pub fn military_build(g: &Game, c: CityId, threat: i32, ok: impl Fn(&Choice) -> bool) -> Option<(Choice, &'static str)> {
    let o = MILITARY_BUILD.iter().find_map(|f| f(g, c, threat).filter(|o| ok(&o.value)))?;
    let why = o.why;
    Some((fired(g, g.cities[c].owner, "military_build", o, 0), why))
}

/// Whether the army is kept whatever its upkeep (`finance::disband_military` skipped).
const KEEPS_ARMY: &[fn(&Game, PlayerId) -> Option<Override<bool>>] = &[crate::probes::keeps_army];

/// Does player `p` keep its army ([`KEEPS_ARMY`]; standard: no)?
pub fn keeps_army(g: &Game, p: PlayerId) -> bool {
    match KEEPS_ARMY.iter().find_map(|f| f(g, p)) {
        Some(o) => fired(g, p, "keeps_army", o, i64::from(o.value)),
        None => false,
    }
}

/// The tech to research before the standard choice (`research::choose`, after the essentials).
const RESEARCH: &[fn(&Game, PlayerId) -> Option<Override<TechType>>] = &[crate::probes::research];

/// Player `p`'s research by [`RESEARCH`], or `None` for the standard choice.
pub fn research(g: &Game, p: PlayerId) -> Option<TechType> {
    let o = RESEARCH.iter().find_map(|f| f(g, p))?;
    Some(fired(g, p, "research", o, o.value.idx() as i64))
}

/// Peace with an enemy in `diplomacy::manage`: `true` seeks it, `false` fights on.
const PEACE: &[fn(&Game, PlayerId, TeamId) -> Option<Override<bool>>] = &[crate::probes::peace_stance];

/// Player `p`'s stance on peace with `enemy` ([`PEACE`]), or `None` for the standard's.
pub fn peace(g: &Game, p: PlayerId, enemy: TeamId) -> Option<bool> {
    let o = PEACE.iter().find_map(|f| f(g, p, enemy))?;
    Some(fired(g, p, "peace", o, i64::from(o.value)))
}

/// A peace offered by `their_team` (`diplomacy::judge_offer`): `true` takes it, `false` refuses.
const ACCEPT_PEACE: &[fn(&Game, PlayerId, TeamId) -> Option<Override<bool>>] = &[crate::probes::accept_peace];

/// Does player `p` take a peace `their_team` offers ([`ACCEPT_PEACE`]), or `None` as standard?
pub fn accept_peace(g: &Game, p: PlayerId, their_team: TeamId) -> Option<bool> {
    let o = ACCEPT_PEACE.iter().find_map(|f| f(g, p, their_team))?;
    Some(fired(g, p, "accept_peace", o, i64::from(o.value)))
}

/// Whether a player declares wars at all (war bribes in `diplomacy::judge_offer`).
const DECLARES_WARS: &[fn(&Game, PlayerId) -> Option<Override<bool>>] = &[crate::probes::declares_wars];

/// Does player `p` declare wars ([`DECLARES_WARS`]; standard: yes)?
pub fn declares_wars(g: &Game, p: PlayerId) -> bool {
    match DECLARES_WARS.iter().find_map(|f| f(g, p)) {
        Some(o) => fired(g, p, "declares_wars", o, i64::from(o.value)),
        None => true,
    }
}

/// A player's wars in `diplomacy::manage` once it is at peace with every civilization: the
/// override prepares or declares its own (or none) and answers that it decided.
const WAR: &[fn(&mut Game, PlayerId) -> Option<Override<bool>>] = &[crate::probes::manage_war];

/// Did [`WAR`] decide player `p`'s wars (the standard's war preparation is then skipped)?
pub fn war(g: &mut Game, p: PlayerId) -> bool {
    for f in WAR {
        if let Some(o) = f(g, p) {
            return fired(g, p, "war", o, i64::from(o.value));
        }
    }
    false
}

/// Who declares raid wars (`diplomacy::declare_raid`; standard: nobody).
const RAID_WARS: &[fn(&Game, PlayerId) -> Option<Override<bool>>] = &[crate::traits::raid_wars, crate::esus::raid_wars];

/// The reason player `p` declares raid wars ([`RAID_WARS`]), or `None`: it does not (standard:
/// no; an entry answering `false` is recorded and keeps the standard).
pub fn raid_wars(g: &Game, p: PlayerId) -> Option<&'static str> {
    let o = RAID_WARS.iter().find_map(|f| f(g, p))?;
    let why = o.why;
    let value = o.value;
    fired(g, p, "raid_wars", o, i64::from(value)).then_some(why)
}

/// Whether a player keeps every city it conquers (`diplomacy::raze_conquered_city`).
const KEEPS_CONQUESTS: &[fn(&Game, PlayerId) -> Option<Override<bool>>] = &[crate::traits::keeps_conquests];

/// Does player `p` keep every conquest ([`KEEPS_CONQUESTS`]; standard: no)?
pub fn keeps_conquests(g: &Game, p: PlayerId) -> bool {
    match KEEPS_CONQUESTS.iter().find_map(|f| f(g, p)) {
        Some(o) => fired(g, p, "keeps_conquests", o, i64::from(o.value)),
        None => false,
    }
}

/// How often civics are reviewed (turns) and the summed civic value a change must gain, given the
/// standard's (`empire::civics`).
const CIVIC_CADENCE: &[fn(&Game, PlayerId) -> Option<Override<(i32, i32)>>] = &[crate::traits::civic_cadence];

/// Player `p`'s civic review cadence ([`CIVIC_CADENCE`]).
pub fn civic_cadence(g: &Game, p: PlayerId, standard: (i32, i32)) -> (i32, i32) {
    match CIVIC_CADENCE.iter().find_map(|f| f(g, p)) {
        Some(o) => fired(g, p, "civic_cadence", o, o.value.0 as i64),
        None => standard,
    }
}

/// The free promotion a rule grants a unit, chosen among `options` (the rules' default: none
/// chosen).
const FREE_PROMOTION: &[fn(&Game, PlayerId, &[PromotionType]) -> Option<Override<PromotionType>>] =
    &[|g, p, options| crate::cards_economy::choose_free_promotion(g, p, options).map(|x| Override::new(x, "card_economy"))];

/// Player `p`'s free promotion among `options` ([`FREE_PROMOTION`]).
pub fn free_promotion(g: &Game, p: PlayerId, options: &[PromotionType]) -> Option<PromotionType> {
    let o = FREE_PROMOTION.iter().find_map(|f| f(g, p, options))?;
    Some(fired(g, p, "free_promotion", o, o.value.idx() as i64))
}

/// The free resource a rule grants a city, chosen among `options` (the rules' default: none
/// chosen).
const FREE_BONUS: &[fn(&Game, PlayerId, &[BonusType]) -> Option<Override<BonusType>>] =
    &[|g, p, options| crate::cards_economy::choose_free_bonus(g, p, options).map(|x| Override::new(x, "card_economy"))];

/// Player `p`'s free resource among `options` ([`FREE_BONUS`]).
pub fn free_bonus(g: &Game, p: PlayerId, options: &[BonusType]) -> Option<BonusType> {
    let o = FREE_BONUS.iter().find_map(|f| f(g, p, options))?;
    Some(fired(g, p, "free_bonus", o, o.value.idx() as i64))
}

/// What content records in telemetry about a player once a turn (the probe it plays).
const INTENTS: &[fn(&Game, PlayerId)] = &[crate::probes::intent];

/// [`INTENTS`] for player `p` (telemetry on).
pub fn intents(g: &Game, p: PlayerId) {
    for f in INTENTS {
        f(g, p);
    }
}

// ---------------------------------------------------------------------------------------------
// Executors
// ---------------------------------------------------------------------------------------------

/// Orders for a group (`head`: its head unit) before its role's logic (`units::play`): true if
/// given. Not for the barbarians.
const GROUP: &[fn(&Ai, &mut Game, &mut View, GroupId, UnitId) -> bool] = &[
    crate::civs::unit, // civ-mechanics
    |_, g, v, grp, head| crate::cards_economy::unit(g, v, grp, head), // the cards (docs/CARDS.md)
];

/// Did one of [`GROUP`]'s executors give the group its orders?
pub fn group(ai: &Ai, g: &mut Game, v: &mut View, grp: GroupId, head: UnitId) -> bool {
    GROUP.iter().any(|f| f(ai, g, v, grp, head))
}

/// Orders for a sea worker before the generic worker's (`workers::worker`): true if given.
const SEA_WORKER: &[fn(&mut Game, &mut View, GroupId, UnitId) -> bool] = &[crate::civs::sea_worker];

/// Did one of [`SEA_WORKER`]'s executors give the sea worker its orders?
pub fn sea_worker(g: &mut Game, v: &mut View, grp: GroupId, u: UnitId) -> bool {
    SEA_WORKER.iter().any(|f| f(g, v, grp, u))
}

/// A field group's job of content's own, in `military::army`'s chain (`JobKind::TraitRaid`,
/// after the hunt): true if the group acted. A Raiders stack's raid.
const FIELD_JOB: &[fn(&mut Game, &mut View, GroupId, UnitId) -> bool] = &[crate::traits::raid];

/// Did one of [`FIELD_JOB`]'s executors act with the group?
pub fn field_job(g: &mut Game, v: &mut View, grp: GroupId, u: UnitId) -> bool {
    FIELD_JOB.iter().any(|f| f(g, v, grp, u))
}

/// Before a field army stack's orders (`military::merge`): a Raiders stack pillages.
const BEFORE_ARMY: &[fn(&mut Game, &mut View, GroupId)] = &[crate::traits::before_army];

/// [`BEFORE_ARMY`] for group `grp`.
pub fn before_army(g: &mut Game, v: &mut View, grp: GroupId) {
    for f in BEFORE_ARMY {
        f(g, v, grp);
    }
}

/// After a field army stack's orders (`units::play`, the raid walk): a Raiders stack pillages.
const AFTER_ARMY: &[fn(&mut Game, &View, GroupId)] = &[crate::traits::after_army];

/// [`AFTER_ARMY`] for group `grp`.
pub fn after_army(g: &mut Game, v: &View, grp: GroupId) {
    for f in AFTER_ARMY {
        f(g, v, grp);
    }
}

/// What a content executor did with a great person (`units::great_person`).
#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub enum GreatPerson {
    /// Used up.
    Used,
    /// Kept safe in the capital while its content waits.
    Wait,
    /// Not content's: the generic great person's play.
    Free,
}

/// A great person's content hooks.
const GREAT_PERSON: &[fn(&mut Game, UnitId) -> GreatPerson] = &[];

/// The first of [`GREAT_PERSON`]'s answers for great person `u` that is not [`GreatPerson::Free`].
pub fn great_person(g: &mut Game, u: UnitId) -> GreatPerson {
    for f in GREAT_PERSON {
        let plan = f(g, u);
        if plan != GreatPerson::Free {
            return plan;
        }
    }
    GreatPerson::Free
}

/// A worker group that keeps its job when enemies come near (`units::play`): one sent to build
/// Siege Lines under a besieging stack, which escorts it (docs/CARDS.md).
const KEEPS_JOB: &[fn(&Game, GroupId) -> bool] = &[crate::cards_map_rules::escorted_siege_work];

/// Does worker group `grp` keep its job ([`KEEPS_JOB`])?
pub fn keeps_job(g: &Game, grp: GroupId) -> bool {
    KEEPS_JOB.iter().any(|f| f(g, grp))
}

/// Whether a spell may be cast now by the generic spell choices (`casting::choose_spell`,
/// `magic::choose_turn_spell`): a world spell waits for its moment (`world_spells::ready`).
const MAY_CAST: &[fn(&Game, PlayerId, SpellType) -> bool] = &[crate::world_spells::ready];

/// May player `p` cast `spell` now ([`MAY_CAST`])?
pub fn may_cast(g: &Game, p: PlayerId, spell: SpellType) -> bool {
    MAY_CAST.iter().all(|f| f(g, p, spell))
}

/// Spells content casts itself, which the generic end-of-turn choice leaves alone.
const OWN_SPELL: &[fn(&GameData, SpellType) -> bool] = &[];

/// Is `spell` content's own ([`OWN_SPELL`])?
pub fn own_spell(d: &GameData, spell: SpellType) -> bool {
    OWN_SPELL.iter().any(|f| f(d, spell))
}

/// Units content trains and plays itself, which take no generic caster role (`mana::is_arcane`):
/// the battle magic cards' own arcane units.
const OWN_UNIT: &[fn(&GameData, UnitType) -> bool] = &[crate::cards_battle_magic::trains_for_itself];

/// Is unit type `t` content's own ([`OWN_UNIT`])?
pub fn own_unit(d: &GameData, t: UnitType) -> bool {
    OWN_UNIT.iter().any(|f| f(d, t))
}

// ---------------------------------------------------------------------------------------------
// Value terms
// ---------------------------------------------------------------------------------------------

/// A contributor's value `after`, its change from `before` named for the decision log: entry `i`
/// of `names`, which follow the contributors' list.
fn logged(kind: &'static str, names: &[&'static str], i: usize, before: i32, after: i32) -> i32 {
    crate::decision_log::term(kind, names.get(i).copied().unwrap_or("content"), i64::from(after) - i64::from(before));
    after
}

/// What building `b` is worth in city `c`, from the generic estimate (`production::building_value`),
/// each term in turn.
const BUILDING_VALUE: &[fn(&Game, CityId, BuildingType, i32) -> i32] = &[
    crate::civs::building_value, // civ-mechanics
    crate::cards_economy::building_value, // the cards (docs/CARDS.md)
    crate::traits::building_value, // trait-play
];

/// [`BUILDING_VALUE`] on `value`.
pub fn building_value(g: &Game, c: CityId, b: BuildingType, value: i32) -> i32 {
    let names = ["civ", "cards_economy", "trait"];
    BUILDING_VALUE.iter().enumerate().fold(value, |v, (i, f)| logged("building", &names, i, v, f(g, c, b, v)))
}

/// The cards' buildings, added inside the generic estimate (`production::generic_building_value`).
const BUILDING_TERMS: &[fn(&Game, CityId, BuildingType, i32) -> i32] = &[
    crate::cards_map_rules::building_value,
    crate::cards_battle_arms::building_value,
    crate::cards_world_spells_2::building_value,
    crate::cards_battle_more::building_value,
];

/// The sum of [`BUILDING_TERMS`] for building `b` in city `c` under `threat`.
pub fn building_terms(g: &Game, c: CityId, b: BuildingType, threat: i32) -> i32 {
    BUILDING_TERMS.iter().map(|f| f(g, c, b, threat)).sum()
}

/// What civic `civic` is worth to a player, from the generic estimate (`empire::civic_value`).
const CIVIC_VALUE: &[fn(&Game, PlayerId, CivicType, i32) -> i32] = &[
    crate::cards_economy::civic_value, // the cards (docs/CARDS.md)
    crate::civs::civic_value, // civ-mechanics
];

/// [`CIVIC_VALUE`] on `value`.
pub fn civic_value(g: &Game, p: PlayerId, civic: CivicType, value: i32) -> i32 {
    let names = ["cards_economy", "civ"];
    CIVIC_VALUE.iter().enumerate().fold(value, |v, (i, f)| logged("civic", &names, i, v, f(g, p, civic, v)))
}

/// What researching `t` is worth to a player, from the generic estimate (`research::tech_value`;
/// every term adds to it).
const TECH_VALUE: &[fn(&Game, PlayerId, TechType, i32) -> i32] = &[
    crate::civs::tech_value, // civ-mechanics: the unique units' techs, the civilization's own
    crate::traits::tech_value, // trait-play
];

/// [`TECH_VALUE`] on `value`.
pub fn tech_value(g: &Game, p: PlayerId, t: TechType, value: i32) -> i32 {
    let names = ["civ", "trait"];
    TECH_VALUE.iter().enumerate().fold(value, |v, (i, f)| logged("tech", &names, i, v, f(g, p, t, v)))
}

/// What promotion `promo` is worth to unit `u`, from the generic estimate (`units::best_promotion`).
const PROMOTION_VALUE: &[fn(&Game, UnitId, PromotionType, i32) -> i32] = &[
    crate::civs::promotion_value, // civ-mechanics
    crate::traits::promotion_value, // trait-play
    crate::cards_battle_magic::promotion_value, // the battle cards (docs/CARDS.md)
    crate::cards_battle_more::promotion_value,
];

/// [`PROMOTION_VALUE`] on `value`.
pub fn promotion_value(g: &Game, u: UnitId, promo: PromotionType, value: i32) -> i32 {
    let names = ["civ", "trait", "cards_battle_magic", "cards_battle_more"];
    PROMOTION_VALUE.iter().enumerate().fold(value, |v, (i, f)| logged("promotion", &names, i, v, f(g, u, promo, v)))
}

/// What casting `spell` with unit `u` is worth to the generic spell choices, from FfH's estimate
/// (0 or less: not cast there).
const SPELL_VALUE: &[fn(&Game, UnitId, SpellType, i32) -> i32] = &[crate::civs::spell_value];

/// [`SPELL_VALUE`] on `value`.
pub fn spell_value(g: &Game, u: UnitId, spell: SpellType, value: i32) -> i32 {
    let names = ["civ"];
    SPELL_VALUE.iter().enumerate().fold(value, |v, (i, f)| logged("spell", &names, i, v, f(g, u, spell, v)))
}

/// What a city site at `q` is worth to a player, from `AI_foundValue` (`sites::compute`; 0 or
/// less: no site).
const SITE_VALUE: &[fn(&Game, PlayerId, PlotIdx, i32) -> i32] = &[crate::civs::site_value, crate::doom_sites::site_value];

/// [`SITE_VALUE`] on `value`.
pub fn site_value(g: &Game, p: PlayerId, q: PlotIdx, value: i32) -> i32 {
    SITE_VALUE.iter().fold(value, |v, f| f(g, p, q, v))
}

/// What one more mana node of a type is worth to a player (`mana::node_value`).
const NODE_VALUE: &[fn(&Game, PlayerId, BonusType, i32) -> i32] = &[crate::traits::node_value];

/// [`NODE_VALUE`] on `value`.
pub fn node_value(g: &Game, p: PlayerId, bonus: BonusType, value: i32) -> i32 {
    NODE_VALUE.iter().fold(value, |v, f| f(g, p, bonus, v))
}

/// What a resource is worth to a player in a deal (`trade::bonus_trade_val`; `change` +1 gained,
/// -1 given).
const BONUS_TRADE_VALUE: &[fn(&Game, PlayerId, BonusType, i32, i32) -> i32] = &[crate::traits::bonus_trade_value];

/// [`BONUS_TRADE_VALUE`] on `value`.
pub fn bonus_trade_value(g: &Game, p: PlayerId, bonus: BonusType, change: i32, value: i32) -> i32 {
    BONUS_TRADE_VALUE.iter().fold(value, |v, f| f(g, p, bonus, change, v))
}

/// A content improvement's value on plot `q`, in place of the generic estimate
/// (`workers::build_value`): the great-person cards' improvements, a card's battle improvement.
const BUILD_VALUE: &[fn(&Game, PlayerId, PlotIdx, BuildType, ImprovementType) -> Option<i32>] = &[
    |g, p, q, _, imp| crate::cards_map_rules::build_value(g, p, q, imp),
    |g, p, q, build, _| crate::cards_battle_arms::build_value(g, p, q, build),
];

/// The first of [`BUILD_VALUE`]'s values for `build` (making `imp`) on plot `q`, if any.
pub fn build_value(g: &Game, p: PlayerId, q: PlotIdx, build: BuildType, imp: ImprovementType) -> Option<i32> {
    BUILD_VALUE.iter().find_map(|f| f(g, p, q, build, imp))
}

/// What a city's process is worth beyond the generic estimate (`production::process_value`).
const PROCESS_TERMS: &[fn(&Game, CityId, ProcessType) -> i32] = &[crate::cards_economy::process_value];

/// The sum of [`PROCESS_TERMS`].
pub fn process_terms(g: &Game, c: CityId, pr: ProcessType) -> i32 {
    PROCESS_TERMS.iter().map(|f| f(g, c, pr)).sum()
}

/// The weight of keeping the current state religion, from the standard's (`empire::religion`).
const RELIGION_STICKINESS: &[fn(&Game, PlayerId, i32) -> i32] = &[crate::traits::religion_stickiness];

/// [`RELIGION_STICKINESS`] on `value`.
pub fn religion_stickiness(g: &Game, p: PlayerId, value: i32) -> i32 {
    RELIGION_STICKINESS.iter().fold(value, |v, f| f(g, p, v))
}

/// Gold a player keeps: the spenders (hurrying, upgrades, gold in deals, council costs) and the
/// sliders leave it in the treasury. A spender adds it once to its own reserve: it rises with the
/// gold (the Khazad's vault level), so a multiple of it would never be reached.
const GOLD_FLOOR: &[fn(&Game, PlayerId) -> i32] = &[crate::civs::gold_floor];

/// The sum of [`GOLD_FLOOR`] for player `p`.
pub fn gold_floor(g: &Game, p: PlayerId) -> i32 {
    GOLD_FLOOR.iter().map(|f| f(g, p)).sum()
}

/// Gold a player saves toward (`empire::sliders` keeps a gold rate that reaches it in about 20
/// turns); 0: none.
const GOLD_TARGET: &[fn(&Game, PlayerId) -> i32] = &[crate::civs::gold_target];

/// The sum of [`GOLD_TARGET`] for player `p`.
pub fn gold_target(g: &Game, p: PlayerId) -> i32 {
    GOLD_TARGET.iter().map(|f| f(g, p)).sum()
}

/// The gold a player keeps after an upgrade (`units::upgrade`), from the standard reserve.
const UPGRADE_RESERVE: &[fn(&Game, PlayerId, i32) -> i32] = &[crate::traits::upgrade_reserve];

/// [`UPGRADE_RESERVE`] on `reserve`.
pub fn upgrade_reserve(g: &Game, p: PlayerId, reserve: i32) -> i32 {
    UPGRADE_RESERVE.iter().fold(reserve, |v, f| f(g, p, v))
}

/// Settlers a player builds at a time beyond the generic number (`expansion::settler_choice`).
const EXTRA_SETTLERS: &[fn(&Game, PlayerId) -> i32] = &[crate::traits::extra_settlers];

/// The sum of [`EXTRA_SETTLERS`] for player `p`.
pub fn extra_settlers(g: &Game, p: PlayerId) -> i32 {
    EXTRA_SETTLERS.iter().map(|f| f(g, p)).sum()
}

/// The strength (percent) a player's fighters have that neither the power rating nor a unit
/// type's strength counts (the war bar, `diplomacy::war_bar`, and the best attack).
const ATTACK_BONUS_PCT: &[fn(&Game, PlayerId) -> i32] = &[crate::traits::attack_bonus_pct];

/// The sum of [`ATTACK_BONUS_PCT`] for player `p`.
pub fn attack_bonus_pct(g: &Game, p: PlayerId) -> i32 {
    ATTACK_BONUS_PCT.iter().map(|f| f(g, p)).sum()
}

/// What a lasting summon of `strength`, cast `n` at a time, is worth to a player at peace with no
/// enemy about (`magic::summon_value`; the generic value is 0 then).
const PEACE_SUMMON: &[fn(&Game, PlayerId, i32, i32) -> i32] = &[crate::traits::peace_summon];

/// The sum of [`PEACE_SUMMON`].
pub fn peace_summon(g: &Game, p: PlayerId, strength: i32, n: i32) -> i32 {
    PEACE_SUMMON.iter().map(|f| f(g, p, strength, n)).sum()
}
