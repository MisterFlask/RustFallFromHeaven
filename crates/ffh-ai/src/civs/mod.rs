//! Civilization-specific play (item `civ-mechanics`): rules some civilizations have that the
//! generic AI does not see. Each civilization has a module here implementing [`CivPlay`]; the
//! generic AI calls the hooks below at fixed points, and a civilization overrides only the hooks
//! it needs (the defaults change nothing). Every hook dispatches on [`civ`], so games without a
//! civilization play exactly as before (same checksums), and `FFH_AI_CIV_OFF` turns a
//! civilization's logic off for measurement ([`enabled`]).
//!
//! Hooks (registered in `ext.rs`, whose readers the generic AI calls) and where they are read:
//! - [`production`]: `production::decide`, right after the settler step;
//! - [`turn`]: once per turn in `play_turn`, after the empire, diplomacy and the view, before any
//!   unit moves (empire-level actions: world spells, rituals, ...);
//! - [`unit`]: `units::play`, before a group's role logic (true = the group got its orders);
//! - [`sea_worker`]: `workers::worker` for sea workers;
//! - [`spell_value`]: `casting::choose_spell`, the value of each castable spell (0 or less: not
//!   cast by the end-of-turn spell choice);
//! - [`building_value`]: `production::building_value` (what production, research and spells use),
//!   with a floor for the civilization's own buildings (`own.rs`);
//! - [`tech_value`]: `research::tech_value`;
//! - [`tech_goals`]: `tech_plan::goals`, the civilization's research plan (FfH's
//!   `AI_chooseTech` beelines), and after it [`own_tech`], its own content's nearest tech (`own.rs`);
//! - [`promotion_value`]: `units::best_promotion`, the value of each promotion a unit can take;
//! - [`civic_value`]: `empire::civic_value` (civics, the finance guard and research use it);
//! - [`site_value`]: `sites::compute`, the value of a city site;
//! - [`gold_target`], [`gold_floor`]: `empire::sliders` saves toward the target, and the gold
//!   spenders (hurrying, upgrades, deals, council costs) leave the floor.
//!
//! What each civilization does is described in its module (docs/AI.md, "Civilization-specific").

use ffh_core::game::Game;
use ffh_core::ids::*;
use ffh_data::*;

use crate::production::Choice;
use crate::view::View;
use crate::Ai;

pub(crate) mod amurites;
mod balseraphs;
mod bannor;
mod calabim;
mod clan_of_embers;
pub(crate) mod doviello;
mod elohim;
mod grigori;
mod hippus;
pub(crate) mod illians;
mod infernal;
mod khazad;
mod kuriotates;
mod lanun;
mod ljosalfar;
mod luchuirp;
mod malakim;
pub(crate) mod own;
mod sheaim;
mod sidar;
mod svartalfar;
pub(crate) mod world_spell;

#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub enum Civ {
    Amurites,
    Balseraphs,
    Bannor,
    Calabim,
    ClanOfEmbers,
    Doviello,
    Elohim,
    Grigori,
    Hippus,
    Illians,
    Infernal,
    Khazad,
    Kuriotates,
    Lanun,
    Ljosalfar,
    Luchuirp,
    Malakim,
    Sheaim,
    Sidar,
    Svartalfar,
    Other,
}

const NAMES: [(&str, Civ); 20] = [
    ("AMURITES", Civ::Amurites),
    ("BALSERAPHS", Civ::Balseraphs),
    ("BANNOR", Civ::Bannor),
    ("CALABIM", Civ::Calabim),
    ("CLAN_OF_EMBERS", Civ::ClanOfEmbers),
    ("DOVIELLO", Civ::Doviello),
    ("ELOHIM", Civ::Elohim),
    ("GRIGORI", Civ::Grigori),
    ("HIPPUS", Civ::Hippus),
    ("ILLIANS", Civ::Illians),
    ("INFERNAL", Civ::Infernal),
    ("KHAZAD", Civ::Khazad),
    ("KURIOTATES", Civ::Kuriotates),
    ("LANUN", Civ::Lanun),
    ("LJOSALFAR", Civ::Ljosalfar),
    ("LUCHUIRP", Civ::Luchuirp),
    ("MALAKIM", Civ::Malakim),
    ("SHEAIM", Civ::Sheaim),
    ("SIDAR", Civ::Sidar),
    ("SVARTALFAR", Civ::Svartalfar),
];

/// Per civilization type: the [`Civ`] whose logic it plays (`Civ::Other` when it has none or is
/// turned off by `FFH_AI_CIV_OFF`, [`crate::switches::CIV`]). Built once from the game data and
/// the environment.
fn table(d: &GameData) -> &'static [Civ] {
    static TABLE: std::sync::OnceLock<Vec<Civ>> = std::sync::OnceLock::new();
    TABLE.get_or_init(|| {
        d.civilizations
            .keys()
            .map(|c| {
                if !crate::switches::CIV.civ_on(d, c) {
                    return Civ::Other;
                }
                let name = d.civilizations[c].base.type_.trim_start_matches("CIVILIZATION_");
                NAMES.iter().find(|(n, _)| *n == name).map_or(Civ::Other, |&(_, civ)| civ)
            })
            .collect()
    })
}

/// The player's civilization as far as civilization-specific play goes: `Civ::Other` for
/// civilizations without any, and for those turned off by `FFH_AI_CIV_OFF` (see [`enabled`]).
pub fn civ(g: &Game, p: PlayerId) -> Civ {
    g.player_get_civilization_type(p).map_or(Civ::Other, |c| table(g.d)[c.idx()])
}

/// False when the player's civilization-specific play is turned off: `FFH_AI_CIV_OFF` lists
/// civilizations (`CIVILIZATION_KHAZAD` or `KHAZAD`, comma-separated, or `all`) that play as
/// generic civs (`FFH_AI_CIV_ONLY`: the only ones that do not; [`crate::switches::CIV`]). A
/// measurement switch (civ X with and without its logic, against the same opponents, in one
/// binary); it is read once and never changes during a game, so play stays deterministic, and the
/// run cache keys runs by every `FFH_*` variable. It covers the civilizations' research plans
/// ([`tech_goals`]) too.
pub fn enabled(g: &Game, p: PlayerId) -> bool {
    civ(g, p) != Civ::Other
}

/// A civilization's research plan (`tech_plan::goals`, from FfH's `AI_chooseTech`).
#[derive(Clone, Debug, Default)]
pub struct TechGoals {
    /// The early military tech it heads for before Bronze Working when its leader has no
    /// favorite; knowing it counts as having reached `AI_chooseTech`'s military tier 2.
    pub early_military: Option<&'static str>,
    /// The religion tech of its lore, preferred over every other early religion.
    pub religion: Option<&'static str>,
    /// `AI_chooseTech`'s "Civ Specific" beelines, in order.
    pub beelines: Vec<&'static str>,
}

/// A civilization's own play. Every method defaults to "nothing special".
#[allow(unused_variables)]
pub trait CivPlay: Sync {
    /// A production choice, asked right after the settler step of `production::decide`.
    fn production(&self, ai: &Ai, g: &Game, c: CityId, threat: i32) -> Option<Choice> {
        None
    }
    /// Empire-level actions, once per turn before any unit moves.
    fn turn(&self, ai: &Ai, g: &mut Game, v: &mut View) {}
    /// Orders for a group (`head` is its head unit) before its role's logic; true if given.
    fn unit(&self, ai: &Ai, g: &mut Game, v: &mut View, grp: GroupId, head: UnitId) -> bool {
        false
    }
    /// Orders for a sea worker; true if given.
    fn sea_worker(&self, g: &mut Game, v: &mut View, grp: GroupId, u: UnitId) -> bool {
        false
    }
    /// The end-of-turn spell choice's value of casting `spell` with `u` (`value` is FfH's
    /// estimate); 0 or less and it is not cast there.
    fn spell_value(&self, g: &Game, u: UnitId, spell: SpellType, value: i32) -> i32 {
        value
    }
    /// What building `b` is worth in city `c` (`value` is the generic estimate).
    fn building_value(&self, g: &Game, c: CityId, b: BuildingType, value: i32) -> i32 {
        value
    }
    /// The civilization's research plan (`tech_plan::goals`).
    fn tech_goals(&self, g: &Game, p: PlayerId) -> TechGoals {
        TechGoals::default()
    }
    /// What researching `t` is worth (`value` is the generic estimate, before cost).
    fn tech_value(&self, g: &Game, p: PlayerId, t: TechType, value: i32) -> i32 {
        value
    }
    /// What promotion `promo` is worth to unit `u` when it picks one (`value` is the generic
    /// estimate, `units::promotion_value`).
    fn promotion_value(&self, g: &Game, u: UnitId, promo: PromotionType, value: i32) -> i32 {
        value
    }
    /// What civic `civic` is worth to player `p` (`value` is the generic estimate).
    fn civic_value(&self, g: &Game, p: PlayerId, civic: CivicType, value: i32) -> i32 {
        value
    }
    /// What a city site at `q` is worth to `p` (`value` is `AI_foundValue`; 0 or less: no site).
    fn site_value(&self, g: &Game, p: PlayerId, q: PlotIdx, value: i32) -> i32 {
        value
    }
    /// Gold the treasury saves toward (`empire::sliders` keeps a gold rate that reaches it in
    /// about 20 turns); 0: none.
    fn gold_target(&self, g: &Game, p: PlayerId) -> i32 {
        0
    }
    /// Gold that spending (hurrying, upgrades, gold in deals, council costs) leaves in the
    /// treasury; 0: none.
    fn gold_floor(&self, g: &Game, p: PlayerId) -> i32 {
        0
    }
}

struct Generic;
impl CivPlay for Generic {}

fn play(c: Civ) -> &'static dyn CivPlay {
    match c {
        Civ::Amurites => &amurites::Amurites,
        Civ::Balseraphs => &balseraphs::Balseraphs,
        Civ::Bannor => &bannor::Bannor,
        Civ::Calabim => &calabim::Calabim,
        Civ::ClanOfEmbers => &clan_of_embers::ClanOfEmbers,
        Civ::Doviello => &doviello::Doviello,
        Civ::Elohim => &elohim::Elohim,
        Civ::Grigori => &grigori::Grigori,
        Civ::Hippus => &hippus::Hippus,
        Civ::Illians => &illians::Illians,
        Civ::Infernal => &infernal::Infernal,
        Civ::Khazad => &khazad::Khazad,
        Civ::Kuriotates => &kuriotates::Kuriotates,
        Civ::Lanun => &lanun::Lanun,
        Civ::Ljosalfar => &ljosalfar::Ljosalfar,
        Civ::Luchuirp => &luchuirp::Luchuirp,
        Civ::Malakim => &malakim::Malakim,
        Civ::Sheaim => &sheaim::Sheaim,
        Civ::Sidar => &sidar::Sidar,
        Civ::Svartalfar => &svartalfar::Svartalfar,
        Civ::Other => &Generic,
    }
}

fn of(g: &Game, p: PlayerId) -> &'static dyn CivPlay {
    play(civ(g, p))
}

// ----------------------------------------------------------------------------
// Hooks (called by the generic AI)
// ----------------------------------------------------------------------------

/// The owner's civilization's choice, else what a captured city builds as its founder's
/// ([`illians::captured_ritual`]), else the caster of one of the owner's own spells
/// ([`own::own_caster`]).
pub fn production(ai: &Ai, g: &Game, c: CityId, threat: i32) -> Option<Choice> {
    let p = g.cities[c].owner;
    of(g, p)
        .production(ai, g, c, threat)
        .or_else(|| illians::captured_ritual(g, c, threat))
        .or_else(|| if enabled(g, p) { own::own_caster(g, c, threat) } else { None })
}

pub(crate) fn unit_facility(g: &Game, c: CityId) -> Option<BuildingType> {
    match civ(g, g.cities[c].owner) {
        Civ::Calabim => calabim::first_manor(g, c),
        Civ::Grigori => grigori::infirmary(g, c),
        _ => None,
    }
}

/// The unit of its own the civilization's play wants for its armies now, whichever city trains it
/// (`governor::place_empire_orders` asks a city outside the ones the ladder is asked in).
pub(crate) fn wanted_army_unit(g: &Game, p: PlayerId) -> Option<UnitType> {
    match civ(g, p) {
        Civ::Grigori => grigori::wanted_medic(g, p),
        _ => None,
    }
}

/// Is a unit of this type a hero or of a class of which only so many may stand? Never one to spend (the
/// Arena's fodder, the Shades).
fn hero_or_limited(d: &GameData, info: &UnitInfo) -> bool {
    info.default_unit_ai_type == Some(UnitAIType::UNITAI_HERO)
        || info.unit_class_type.is_some_and(|k| d.unit_classes[k].max_global_instances > 0 || d.unit_classes[k].max_player_instances > 0)
}

/// Whether the civilization keeps casters at any size ([`unique_casters`]) that need a building,
/// the Mage Guild (the Clan's and the Doviello's Shamans need none).
pub(crate) fn keeps_casters(g: &Game, p: PlayerId) -> bool {
    matches!(civ(g, p), Civ::Amurites | Civ::Svartalfar)
}

pub fn turn(ai: &Ai, g: &mut Game, v: &mut View) {
    of(g, v.p).turn(ai, g, v)
}

pub fn unit(ai: &Ai, g: &mut Game, v: &mut View, grp: GroupId, head: UnitId) -> bool {
    of(g, v.p).unit(ai, g, v, grp, head)
}

pub fn sea_worker(g: &mut Game, v: &mut View, grp: GroupId, u: UnitId) -> bool {
    of(g, v.p).sea_worker(g, v, grp, u)
}

pub fn spell_value(g: &Game, u: UnitId, spell: SpellType, value: i32) -> i32 {
    of(g, g.units[u].owner).spell_value(g, u, spell, value)
}

pub fn building_value(g: &Game, c: CityId, b: BuildingType, value: i32) -> i32 {
    let p = g.cities[c].owner;
    let value = of(g, p).building_value(g, c, b, value);
    if enabled(g, p) { own::building_floor(g, c, b, value) } else { value }
}

pub fn tech_value(g: &Game, p: PlayerId, t: TechType, value: i32) -> i32 {
    let value = if enabled(g, p) { value + unique_unit_tech_value(g, p, t) } else { value };
    of(g, p).tech_value(g, p, t, value)
}

/// Casters for a civilization whose casters are its own unique units (the Amurites' Wizards and the
/// Svartalfar's Illusionists, Mages upgraded from level-4 Adepts; the Doviello's and the Clan's
/// Shamans, their Adepts): the generic caster step comes after buildings with a target of
/// (cities + 2) / 4, so these civilizations had almost none. The empire's most productive city,
/// unthreatened and when a unit is affordable, trains casters up to (cities + 2) / 2, first
/// building there what its Adepts need (a Mage Guild, but for the Shamans). They cast by
/// `magic.rs` and upgrade by the generic upgrade. The owner's rule: civilizations use their unique
/// units (CLAUDE.md "AI changes"); the Amurites' round-5 version is in docs/AI_LOG.md.
pub(crate) fn unique_casters(g: &Game, c: CityId, threat: i32) -> Option<Choice> {
    let n = g.players[g.cities[c].owner].cities.len() as i32;
    casters_up_to(g, c, threat, (n + 2) / 2)
}

/// [`unique_casters`] up to `target` casters (also the Arcane and Summoner leaders' corps,
/// `traits::production`). The training city is the most productive one, or a city that already
/// has the building the Adepts need when it makes at least two thirds as many hammers (the most
/// productive city changes as cities grow, and each change built another Mage Guild). Each city is
/// asked by its own civilization (a Tolerant leader's captured cities train their founder's
/// Adepts); one that has no Adept, or lacks its building and cannot have it, is left out.
pub(crate) fn casters_up_to(g: &Game, c: CityId, threat: i32, target: i32) -> Option<Choice> {
    let d = g.d;
    let p = g.cities[c].owner;
    let pl = &g.players[p];
    // A magic leader's army has its casters (`traits::mage_army`): one for every four field units at
    // least, trained also while a raider the garrison holds is in sight.
    let mage_army = crate::traits::mage_army(g, p);
    if threat > 0 && !(mage_army && threat * 2 <= crate::production::garrison(g, p, g.city_plot(c)).1) {
        return None;
    }
    let target = if mage_army { target.max(crate::traits::mage_army_casters(g, p)) } else { target };
    let class = d.ty::<UnitClassType>("UNITCLASS_ADEPT")?;
    // City `o`'s Adept, and the building it needs and `o` lacks: `Some(None)` for one its
    // civilization has not.
    let adept_of = |o: CityId| -> Option<(UnitType, Option<Option<BuildingType>>)> {
        let civ = g.city_civilization_type(o);
        let adept = d.civ_unit(civ, class)?;
        let info = &d.units[adept];
        let needs = info.prereq_building.and_then(|b| d.buildings[b].building_class_type).or(info.prereq_building_class);
        let lacks = needs.filter(|&bc| !g.city_is_has_building_class(o, bc)).map(|_| crate::production::unit_building(d, civ, info));
        Some((adept, lacks))
    };
    let prod = |o: CityId| g.city_yield_rate(o, YieldType::YIELD_PRODUCTION);
    let most = |ready: bool| {
        pl.cities
            .iter()
            .copied()
            .filter(|&o| adept_of(o).is_some_and(|(_, lacks)| if ready { lacks.is_none() } else { lacks != Some(None) }))
            .max_by_key(|&o| (prod(o), std::cmp::Reverse(o)))
    };
    let mut best = most(false)?;
    if let Some(o) = most(true).filter(|&o| prod(o) * 3 >= prod(best) * 2) {
        best = o;
    }
    if best != c {
        return None;
    }
    let casters = crate::production::count_mages(g, p);
    if casters >= target {
        return None;
    }
    let (adept, lacks) = adept_of(c)?;
    if !g.player_can_train(p, adept, false, false, false) {
        return None;
    }
    let at_war = crate::diplomacy::preparing_target(g, pl.team).is_some()
        || g.teams.keys().any(|t| t != pl.team && !g.team_is_barbarian(t) && g.teams[t].alive_count > 0 && g.at_war(pl.team, t));
    if !crate::economy::can_afford_unit(g, p, true, at_war) {
        return None;
    }
    if let Some(b) = lacks.flatten() {
        if !g.city_can_construct(c, b, false, false, false) {
            return None;
        }
        crate::trace!(g, p, "{}: {} for casters", g.cities[c].name, d.buildings[b].base.type_);
        return Some(Choice::Construct(b));
    }
    let u = crate::production::best_unit(g, c, crate::production::Role::Mage)?;
    crate::trace!(g, p, "{}: caster {} ({} of {})", g.cities[c].name, d.units[u].base.type_, casters, target);
    Some(Choice::Train(u, UnitAIType::UNITAI_MAGE))
}

/// The units only this civilization, or it and one other, can train: its unique units, heroes
/// included (a civilization's unit of a class the others lack or replace, `PrereqCiv` units),
/// with a production cost. Built once from the game data.
pub fn unique_units(d: &GameData, civ: CivilizationType) -> &'static [UnitType] {
    static TABLE: std::sync::OnceLock<Vec<Vec<UnitType>>> = std::sync::OnceLock::new();
    &TABLE.get_or_init(|| {
        let playable: Vec<CivilizationType> = d.civilizations.keys().filter(|&c| d.civilizations[c].ai_playable).collect();
        let trains = |c: CivilizationType, u: UnitType| {
            let info = &d.units[u];
            info.unit_class_type.is_some_and(|cl| d.civ_unit(c, cl) == Some(u)) && info.prereq_civ.map_or(true, |pc| pc == c)
        };
        d.civilizations
            .keys()
            .map(|civ| d.units.keys().filter(|&u| d.units[u].production_cost > 0 && trains(civ, u) && playable.iter().filter(|&&o| trains(o, u)).count() <= 2).collect())
            .collect()
    })[civ.idx()]
}

/// Is a unit type a flying transport: a land unit that carries land units (the Kuriotates'
/// Airship, and no other)? No AI code loads or flies the Airship, so no research goes toward it.
fn unused_carrier(info: &UnitInfo) -> bool {
    info.domain_type == Some(DomainType::DOMAIN_LAND) && info.domain_cargo == Some(DomainType::DOMAIN_LAND) && info.cargo_space > 0
}

/// The techs a unit needs: its own and its building's.
fn unit_techs(d: &GameData, info: &UnitInfo) -> Vec<TechType> {
    let mut techs: Vec<TechType> = info.prereq_and_tech.into_iter().chain(info.prereq_and_techs.iter().copied()).collect();
    if let Some(b) = info.prereq_building {
        techs.extend(d.buildings[b].prereq_and_tech);
        techs.extend(d.buildings[b].prereq_and_techs.iter().flatten().copied());
    }
    techs
}

/// Research toward our unique units (the owner's rule: civilizations use their unique units,
/// CLAUDE.md "AI changes"): a tech that completes the techs one of them needs (its own and its
/// building's) is worth 1500, one of those techs before the others are in, 500. Religious units
/// count under their religion only, and an [`unused_carrier`] not at all.
fn unique_unit_tech_value(g: &Game, p: PlayerId, t: TechType) -> i32 {
    let d = g.d;
    let Some(civ) = g.player_get_civilization_type(p) else { return 0 };
    let team = g.players[p].team;
    if g.team_is_has_tech(team, Some(t)) {
        return 0;
    }
    let has = |x: TechType| x == t || g.team_is_has_tech(team, Some(x));
    let mut value = 0;
    for &u in unique_units(d, civ) {
        let info = &d.units[u];
        if unused_carrier(info) || info.prereq_religion.is_some_and(|r| g.player_get_state_religion(p) != Some(r)) {
            continue;
        }
        let techs = unit_techs(d, info);
        if techs.contains(&t) && crate::research::can_field(g, p, u, &techs) {
            value += if techs.iter().all(|&x| has(x)) { 1500 } else { 500 };
        }
    }
    value
}

pub fn tech_goals(g: &Game, p: PlayerId) -> TechGoals {
    of(g, p).tech_goals(g, p)
}

/// The next tech toward the civilization's own content ([`own::own_tech`]; none for a civilization
/// turned off).
pub fn own_tech(g: &Game, p: PlayerId) -> Option<TechType> {
    if enabled(g, p) { own::own_tech(g, p) } else { None }
}

pub fn promotion_value(g: &Game, u: UnitId, promo: PromotionType, value: i32) -> i32 {
    of(g, g.units[u].owner).promotion_value(g, u, promo, value)
}

pub fn civic_value(g: &Game, p: PlayerId, civic: CivicType, value: i32) -> i32 {
    of(g, p).civic_value(g, p, civic, value)
}

pub fn site_value(g: &Game, p: PlayerId, q: PlotIdx, value: i32) -> i32 {
    of(g, p).site_value(g, p, q, value)
}

pub fn gold_target(g: &Game, p: PlayerId) -> i32 {
    of(g, p).gold_target(g, p)
}

pub fn gold_floor(g: &Game, p: PlayerId) -> i32 {
    of(g, p).gold_floor(g, p)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every civilization [`NAMES`] wires is in the data (`CIVILIZATION_<name>`): a renamed one
    /// would fall back to `Civ::Other` without a word, and play none of its logic.
    #[test]
    fn every_civ_name_resolves() {
        let d = ffh_data::global();
        for (name, _) in NAMES {
            assert!(d.ty::<CivilizationType>(&format!("CIVILIZATION_{name}")).is_some(), "CIVILIZATION_{name}");
        }
    }

    #[test]
    fn unique_units_are_the_civilizations_own() {
        let d = ffh_data::global();
        let names = |civ: &str| -> Vec<&str> {
            unique_units(d, d.t::<CivilizationType>(civ)).iter().map(|&u| d.units[u].base.type_.as_str()).collect()
        };
        let khazad = names("CIVILIZATION_KHAZAD");
        for u in ["UNIT_HORNGUARD", "UNIT_TREBUCHET", "UNIT_DWARVEN_CANNON", "UNIT_MAROS", "UNIT_DWARVEN_SLINGER"] {
            assert!(khazad.contains(&u), "{u} in {khazad:?}");
        }
        for u in ["UNIT_AXEMAN", "UNIT_WORKER", "UNIT_CATAPULT", "UNIT_DONAL"] {
            assert!(!khazad.contains(&u), "{u} in {khazad:?}");
        }
        let bannor = names("CIVILIZATION_BANNOR");
        for u in ["UNIT_DEMAGOG", "UNIT_FLAGBEARER", "UNIT_DONAL"] {
            assert!(bannor.contains(&u), "{u} in {bannor:?}");
        }
        assert!(names("CIVILIZATION_CALABIM").contains(&"UNIT_VAMPIRE"));
    }

    /// A Tolerant leader's captured city trains its founder's Adepts: the Doviello's Shamans, which
    /// need no Mage Guild.
    #[test]
    fn a_captured_city_trains_its_founders_adepts() {
        let (mut g, _, captured) = crate::testkit::tolerant_game(36, "CIVILIZATION_DOVIELLO");
        let p = PlayerId(0);
        let d = g.d;
        let team = g.players[p].team;
        g.team_set_has_tech(team, d.t::<TechType>("TECH_KNOWLEDGE_OF_THE_ETHER"), true, Some(p), false, false);
        // The empire's most productive city, and an income that carries a unit.
        g.city_change_base_yield_rate(captured, YieldType::YIELD_PRODUCTION, 100);
        g.city_change_base_yield_rate(captured, YieldType::YIELD_COMMERCE, 200);
        let shaman = d.t::<UnitType>("UNIT_SHAMAN");
        assert!(g.city_can_train(captured, shaman, false, false, false, false));
        assert!(matches!(casters_up_to(&g, captured, 0, 1), Some(Choice::Train(u, _)) if u == shaman));
    }
}
